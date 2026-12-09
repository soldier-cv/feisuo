package net.findfine.feisuo

import android.app.Activity
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Parcelable
import android.util.Log
import android.widget.Toast
import java.io.File
import java.io.FileOutputStream
import java.util.UUID

/**
 * 飞梭 Android 系统原生"分享到飞梭"集成 Activity。
 * 用户在系统相册、文件管理器、微信等应用中点击"分享"，直接唤起飞梭并推送到常用电脑。
 *
 * 关键实现约束（两条，缺一不可）：
 * 1. ACTION_SEND 附带的 URI 授权是 **Activity 作用域** 的，Activity 一旦
 *    finish()，系统立即回收授权。因此必须在 finish() 之前把字节流落盘到
 *    应用私有暂存区，绝不能"先 finish 再异步读取"。Activity 会保持存活，
 *    但复制本身放到后台线程，授权在复制完成前仍然有效。
 * 2. **复制和推送都不能放在主线程**：core 的 sendFiles 会阻塞等待一次真实
 *    文件传输（4 MiB 分块 + 30 秒 IO 超时，大文件可达数分钟）。放在
 *    onCreate 里就是必然 ANR，系统会直接杀掉进程，用户看到"分享后应用闪退"。
 *    所以整个解析、暂存、推送链路都交给后台线程，完成后再回主线程退出。
 *
 * @author xudong.hua,gemini
 * @since 2026-09-28 11:50 星期一
 */
class ShareTargetActivity : Activity() {

    companion object {
        private const val TAG = "FeisuoShareTarget"
        private const val MAX_SHARED_FILES = 50
    }

    /** 主线程 Handler: 后台线程完成后把提示切回主线程弹 */
    private val mainHandler = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val shareIntent = intent
        val appContext = applicationContext
        Thread({
            try {
                // Activity 保持存活直到这里结束，因此 contentResolver 的 URI
                // 授权仍然有效；大文件复制不会阻塞主线程。
                val staged = stageIncomingShare(shareIntent)
                if (staged.isEmpty()) {
                    toast(appContext, "没有识别到可分享的文件")
                } else {
                    Log.i(TAG, "已暂存 ${staged.size} 个系统分享文件，转后台推送至受信设备")
                    // 暂存区必须有上界，但本次刚复制好的文件不能被裁剪掉。
                    ShareDispatcher.trimStaging(appContext, staged.toSet())
                    when (val outcome = ShareDispatcher.dispatchStaged(staged)) {
                        is ShareDispatcher.Outcome.Sent ->
                            toast(appContext, "已发送 ${outcome.count} 个文件到 ${outcome.targetName}")

                        is ShareDispatcher.Outcome.Deferred ->
                            toast(appContext, "${outcome.reason}；${staged.size} 个文件已暂存，电脑上线后会自动重发")

                        is ShareDispatcher.Outcome.Failed ->
                            toast(appContext, "发送失败：${outcome.reason}；文件已暂存，电脑上线后会自动重发")
                    }
                }
            } catch (e: Throwable) {
                Log.e(TAG, "后台处理分享内容失败: ${e.message}", e)
                toast(appContext, "分享失败：${e.message}")
            } finally {
                // 暂存完成后才释放 URI 授权；Toast 已按顺序排在退出之前。
                mainHandler.post { finish() }
            }
        }, "feisuo-share-dispatch").apply { isDaemon = true }.start()
    }

    /** 线程安全的 Toast: 后台线程不能直接弹, 必须切回主线程 */
    private fun toast(ctx: Context, msg: String) {
        mainHandler.post { Toast.makeText(ctx, msg, Toast.LENGTH_LONG).show() }
    }

    /** 解析并落盘分享内容, 返回暂存文件的绝对路径列表 */
    private fun stageIncomingShare(intent: Intent?): List<String> {
        val action = intent?.action ?: return emptyList()
        val uris = mutableListOf<Uri>()

        when (action) {
            Intent.ACTION_SEND -> extractSingleUri(intent)?.let { uris.add(it) }
            Intent.ACTION_SEND_MULTIPLE -> uris.addAll(extractMultipleUris(intent))
            else -> return emptyList()
        }

        // 微信 / Chrome / 剪贴板类应用经常把内容放在 ClipData 而不是 EXTRA_STREAM,
        // 旧实现只读 EXTRA_STREAM, 这类分享会静默失败(连提示都没有)。
        intent.clipData?.let { clip: ClipData ->
            for (i in 0 until clip.itemCount) {
                clip.getItemAt(i).uri?.let { if (!uris.contains(it)) uris.add(it) }
            }
        }

        if (uris.isEmpty()) return emptyList()

        val stagingDir = FeisuoRuntime.stagingDir(this)
        if (!stagingDir.exists() && !stagingDir.mkdirs()) {
            Log.e(TAG, "创建暂存目录失败: ${stagingDir}")
            return emptyList()
        }

        val staged = mutableListOf<String>()
        for ((index, uri) in uris.take(MAX_SHARED_FILES).withIndex()) {
            // 单个文件失败不应中断整批分享, 故这里不使用 run/continue,
            // 也不用在 inline lambda 里 break/continue (Kotlin 2.x 需显式开启实验特性)
            val target = try {
                stageOne(uri, stagingDir, index)
            } catch (e: Exception) {
                Log.e(TAG, "暂存文件失败: $uri -> ${e.message}")
                null
            }
            if (target != null) {
                staged.add(target.absolutePath)
            }
        }
        return staged
    }

    /** 暂存单个分享项, 返回落盘文件; 读取失败时抛异常交给调用方处理 */
    private fun stageOne(uri: Uri, stagingDir: File, ordinal: Int): File {
        val target = uniqueTarget(stagingDir, resolveDisplayName(uri), ordinal)
        val part = File(stagingDir, ".${target.name}.${UUID.randomUUID()}.part")
        val input = contentResolver.openInputStream(uri)
            ?: throw IllegalStateException("无法读取内容流")
        try {
            input.use { stream ->
                FileOutputStream(part).use { output ->
                    stream.copyTo(output)
                    output.fd.sync()
                }
            }
            if (!part.renameTo(target)) {
                throw IllegalStateException("提交暂存文件失败")
            }
            return target
        } catch (e: Exception) {
            runCatching { part.delete() }
            runCatching { target.delete() }
            throw e
        }
    }

    /** 保留原始显示名，同时避免历史暂存或同批同名文件互相覆盖。 */
    private fun uniqueTarget(stagingDir: File, rawName: String, ordinal: Int): File {
        val base = File(stagingDir, rawName)
        if (!base.exists()) return base
        val stem = base.nameWithoutExtension
        val ext = base.extension.takeIf { it.isNotEmpty() }?.let { ".${it}" }.orEmpty()
        var n = 2
        while (true) {
            val candidate = File(stagingDir, "$stem ($n)$ext")
            if (!candidate.exists()) return candidate
            n += 1
            if (n == Int.MAX_VALUE) {
                return File(stagingDir, "shared_${System.currentTimeMillis()}_${ordinal}_${UUID.randomUUID()}$ext")
            }
        }
    }

    private fun extractSingleUri(intent: Intent): Uri? =
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra<Parcelable>(Intent.EXTRA_STREAM) as? Uri
            }
        }.getOrNull()

    /**
     * 必须整体 runCatching：本方法是 exported 的，
     * 任意应用都能塞一个非 Uri 的 Parcelable 进来。
     * 旧实现里 API 33+ 分支直接 clazz.cast()，会抛 ClassCastException 把进程打崩。
     */
    private fun extractMultipleUris(intent: Intent): List<Uri> =
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableArrayListExtra<Parcelable>(Intent.EXTRA_STREAM)
                    ?.filterIsInstance<Uri>()
                    .orEmpty()
            }
        }.getOrElse { e ->
            Log.w(TAG, "解析 EXTRA_STREAM 失败: ${e.message}")
            emptyList()
        }

    private fun resolveDisplayName(uri: Uri): String {
        val raw = runCatching {
            contentResolver.query(uri, null, null, null, null)?.use { cursor ->
                val index = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                if (index >= 0 && cursor.moveToFirst()) cursor.getString(index) else null
            }
        }.getOrNull()

        val fallback = uri.lastPathSegment?.substringAfterLast('/') ?: "shared_${System.currentTimeMillis()}"
        val name = raw?.takeIf { it.isNotBlank() } ?: fallback

        // 不可信输入必须消毒, 否则 ../ 可以逃出暂存目录
        val safe = name.replace(Regex("[\\\\/:*?\"<>|\\u0000-\\u001F]"), "_").trim { it <= ' ' }
        return safe.takeIf { it.isNotEmpty() && it != "." && it != ".." }
            ?.take(120)
            ?: "shared_${System.currentTimeMillis()}"
    }
}
