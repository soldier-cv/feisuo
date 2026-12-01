package net.findfine.feisuo

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiManager
import android.net.wifi.WifiManager.MulticastLock
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import java.util.concurrent.TimeUnit
import android.util.Log
import android.widget.Toast

/**
 * 飞梭 Android 端前台守护服务 (Session-bound Foreground Service)。
 *
 * 设计定位：随应用启动运行，在应用活跃与锁屏期间持有 Wi-Fi 组播锁，
 * 保证锁屏休眠状态下局域网 UDP 发现不被硬件过滤，文件传输零中断。
 * 遵循非永久常驻原则：用户划掉多任务卡片或在通知栏点击停止时，彻底释放引擎与网络监听，
 * 绝不长期后台驻留。
 *
 * @author xudong.hua,gemini
 * @since 2026-10-08 19:40 星期四
 */
class FeisuoDaemonService : Service() {

    companion object {
        private const val TAG = "FeisuoDaemonService"
        /** 常驻通知渠道。MainActivity 读它检查"通知是否被关掉" */
        const val CHANNEL_ID = "feisuo_daemon_channel"
        private const val ACTION_CHANNEL_ID = "feisuo_approval_channel"
        private const val NOTIFICATION_ID = 42100
        private const val APPROVAL_NOTIFICATION_ID_BASE = 42110
        private const val ACTION_STOP = "net.findfine.feisuo.action.STOP_DAEMON"
        /** 重挂一次常驻通知: 通知权限刚授予 / 设备名刚改完时需要 */
        const val ACTION_REFRESH = "net.findfine.feisuo.action.REFRESH_NOTIFICATION"
        private const val ACTION_ALLOW = "net.findfine.feisuo.action.ALLOW"
        private const val ACTION_REJECT = "net.findfine.feisuo.action.REJECT"
        /** 前台状态变化：由 Activity 生命周期写入，服务再叠加屏幕状态定模式 */
        private const val ACTION_SET_FOREGROUND = "net.findfine.feisuo.action.SET_FOREGROUND"
        private const val EXTRA_FOREGROUND = "foreground"
        private const val EXTRA_APPROVAL_ID = "approval_id"
        /** 改名后随刷新通知一起带进来，省一次阻塞的配置读取 */
        private const val EXTRA_DEVICE_NAME = "device_name"
        /**
         * 传输活跃状态的硬上限。正常传输结束会立刻清掉；这个上限只兜住
         * "core 没投出终态事件"的异常路径，避免发现模式被永久按在活跃档。
         * 与 WakeLock 的 6 小时 acquire 超时保持一致。
         */
        private const val TRANSFER_HARD_LIMIT_MS = 6L * 60 * 60 * 1000

        /**
         * 通知服务主界面的前台状态。
         *
         * 待命判定是 **前台 && 屏幕亮** 两个维度：Activity 的 onPause 在锁屏时
         * 未必立刻回调，只靠它会让整夜亮不着的手机仍持有组播锁。屏幕状态由
         * 本服务自己注册的动态广播维护，两个维度叠加后决定是否切待命。
         *
         * 用户点通知栏「停止」后服务已销毁。此时若 onResume/onPause 再
         * startService，会把刚停掉的服务**重新拉起来** —— 与用户意图相反。
         * 引擎没跑就没有模式可切，所以这里先判引擎。
         */
        fun setForeground(context: Context, foreground: Boolean) {
            FeisuoRuntime.appForeground = foreground
            if (!FeisuoRuntime.isEngineRunning()) return
            try {
                val i = Intent(context, FeisuoDaemonService::class.java)
                    .setAction(ACTION_SET_FOREGROUND)
                    .putExtra(EXTRA_FOREGROUND, foreground)
                context.startService(i)
            } catch (e: Exception) {
                Log.w(TAG, "切换前台状态失败: ${e.message}")
            }
        }

        /**
         * 让运行中的服务重挂一次常驻通知。
         *
         * 为什么必须重挂: Android 13+ 在通知权限**授予之前**发的通知会被丢弃，
         * 授权之后系统不会补发。不重挂的话用户明明点了"允许"，通知栏里
         * 却什么都没有 —— 于是他以为应用没在跑，转头又来问"到底开着没"。
         * 服务已在前台运行时 `startService` 不会触发 12+ 的后台启动限制。
         *
         * @param deviceName 传了就同时更新通知里的设备名（用户刚改完名）。
         */
        fun refreshNotification(context: Context, deviceName: String? = null) {
            try {
                val i = Intent(context, FeisuoDaemonService::class.java)
                    .setAction(ACTION_REFRESH)
                    .apply {
                        if (!deviceName.isNullOrBlank()) putExtra(EXTRA_DEVICE_NAME, deviceName)
                    }
                context.startService(i)
            } catch (e: Exception) {
                Log.w(TAG, "刷新常驻通知失败: ${e.message}")
            }
        }
    }

    private var multicastLock: MulticastLock? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    /** 当前是否待命。初始为活跃（服务由前台 Activity 拉起），退后台才切待命。 */
    @Volatile
    private var standby = false
    /** 屏幕是否点亮。与 FeisuoRuntime.appForeground 一起决定待命模式。 */
    @Volatile
    private var screenOn = true
    /**
     * 是否有传输在跑。传输期强制活跃态：重新拿组播锁、core 恢复全量发现。
     *
     * 用户明确"打开或传输时性能优先，接收文件时再拉满"。待命模式只影响
     * 发现与射频省电，不影响 TCP 吞吐，但既然此刻不考虑电量，就把发现
     * 也拉回全量，避免对端在这段时间里拿不到最新的端口/IP 信息。
     */
    @Volatile
    private var transferActive = false
    /** 本轮传输开始时刻；给"强制活跃 + 唤醒锁"加同样的 6 小时硬上限。 */
    @Volatile
    private var transferActiveSinceMs = 0L
    /**
     * 服务正在销毁。
     *
     * `onDestroy` 先释放组播锁、再关引擎；而 `FeisuoRuntime.shutdown()` 会
     * 在 FFI 内部唤醒传输监听线程，那一刻 Kotlin 的 `engine` 还没置无效。
     * 没有这个标志，watcher 会在锁已释放之后重新 `applyStandby(false)` 并把
     * 组播锁拿回来 —— 之后没有任何人会释放它。
     */
    @Volatile
    private var stopping = false
    private var screenReceiver: BroadcastReceiver? = null
    /** 审批监听线程; 停止服务时必须结束它, 否则它会一直占着引擎句柄 */
    private var approvalThread: Thread? = null
    /**
     * 传输期唤醒锁监听线程。core 把进度流折算成 0↔1 状态，这里阻塞等待，
     * 有传输时拿 CPU + Wi-Fi 锁，传完立刻放 —— 锁屏 Doze 不会挂起大文件。
     */
    private var transferWatcher: Thread? = null
    @Volatile
    private var transferWakeLock: PowerManager.WakeLock? = null
    @Volatile
    private var transferWifiLock: WifiManager.WifiLock? = null
    /**
     * 引擎就绪后读到的本机设备名。
     *
     * 通知文案要在用户改名后立刻跟着变 —— 每次重挂通知都去读一次配置
     * 意味着阻塞 JNI，而通知的刷新入口分散在主线程（onStartCommand），
     * 所以这里只缓存，改名时由调用方显式刷新。
     */
    @Volatile
    private var cachedDeviceName: String = ""

    override fun onCreate() {
        super.onCreate()
        Log.i(TAG, "飞梭守护服务初始化中...")

        // 顺序是硬约束, 不能调整:
        //
        // 1) 先建渠道并**立刻** startForeground。BootReceiver 用的是
        //    startForegroundService, 系统要求 5 秒内必须挂上通知, 否则抛
        //    ForegroundServiceDidNotStartInTimeException 并杀掉进程。
        //    所以这一步必须排在所有耗时操作之前。
        createNotificationChannel()
        startForeground(NOTIFICATION_ID, buildPersistentNotification())

        // 2) 引擎启动是**阻塞** JNI 调用(建 tokio runtime + 绑 UDP/TCP 端口
        //    + 打开 SQLite + 生成 Ed25519 私钥), 绝不能放在主线程。
        //    旧实现就是在 onCreate 里同步调的 —— 与 FeisuoRuntime.ensureEngine
        //    自己的文档注释("必须在后台线程调用")直接矛盾, 而且这条路径
        //    每次开机、每次应用更新都会跑一遍, 是稳定的 ANR/卡顿来源。
        startEngineOnWorker()

        // 3) 屏幕 / 网络监听只是系统服务查询, 很快, 留主线程无妨。
        //    组播锁不在这里无条件拿：引擎还没起来、或此刻屏幕已灭，拿了就是
        //    白白让 Wi-Fi 保持唤醒。引擎就绪或前台状态变化时会按二维状态决定。
        screenOn = getSystemService(PowerManager::class.java)?.isInteractive != false
        registerScreenReceiver()
        registerNetworkCallback()
        // 4) 审批监听与传输唤醒锁监听：两条阻塞 JNI，都必须在后台线程。
        startApprovalWatcher()
        startTransferWatcher()
    }

    /**
     * 监听 core 的审批请求, 弹通知让用户决定允许 / 拒绝。
     *
     * 为什么必须有这个: core 对未受信设备是 **fail-closed** 的 —— 没有能应答的
     * 审批者就直接拒绝。旧实现把审批事件接收端直接丢弃, 结果 Android 上
     * "任何电脑都无法向本机投递文件", 用户连提示都收不到。
     *
     * 跑在独立后台线程: `nativeNextApproval` 会阻塞等待, 绝不能占住主线程。
     */
    private fun startApprovalWatcher() {
        if (approvalThread != null) return
        val t = Thread({
            var seq = 0
            while (!Thread.currentThread().isInterrupted) {
                if (!FeisuoRuntime.isEngineRunning()) {
                    Thread.sleep(1000)
                    continue
                }
                val raw = try {
                    // 2 秒短轮询: 既能及时响应, 又能在服务停止后较快退出
                    NativeBridge.nextApproval(2000)
                } catch (e: Throwable) {
                    Log.w(TAG, "读取审批请求失败: ${e.message}")
                    null
                } ?: continue

                val req = runCatching { org.json.JSONObject(raw) }.getOrNull() ?: continue
                val id = req.optString("approval_id")
                if (id.isEmpty()) continue
                seq += 1
                postApprovalNotification(id, req, seq)
            }
        }, "feisuo-approval-watch")
        t.isDaemon = true
        approvalThread = t
        t.start()
    }

    private fun postApprovalNotification(
        approvalId: String,
        req: org.json.JSONObject,
        seq: Int,
    ) {
        val from = req.optString("sender_name").ifBlank { "未知设备" }
        val count = req.optInt("file_count", 0)
        val size = req.optString("total_size_formatted").ifBlank { "未知大小" }

        // 「每次匹配码」等级：本机生成、显示给本机用户的 6 位码。
        //
        // 旧方向（发起方出码、接收方输入）下这里必须是空串 ——
        // 通知栏没有输入框，所以从通知栏允许必然失败。这是那个方向独有的死结。
        //
        // 现在方向是"接收方出码、发起方输入"，**缺的输入框变成了对端的**，
        // 于是通知栏只要把码显示出来就够了：用户念给对方，对方敲进自己的
        // 界面。见 core/src/transport/server.rs 的 ApprovalManager::challenge_for。
        val needsCode = req.optBoolean("requires_grant_code", false)
        val challenge = req.optString("grant_challenge").orEmpty().trim()
        // 码排成 3+3：念的时候需要在中间停顿，连读 6 位极易听错。
        val challengeText = if (challenge.length == 6) {
            challenge.substring(0, 3) + " " + challenge.substring(3)
        } else {
            challenge
        }

        fun actionPending(action: String, requestCode: Int): PendingIntent {
            val i = Intent(this, FeisuoDaemonService::class.java)
                .setAction(action)
                .putExtra(EXTRA_APPROVAL_ID, approvalId)
            return PendingIntent.getService(
                this, requestCode, i,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

        val n = Notification.Builder(this, ACTION_CHANNEL_ID)
            .setContentTitle("$from 请求发送 $count 个文件")
            .setContentText(
                if (needsCode && challengeText.isNotBlank()) {
                    "共 $size · 念给对方核对：$challengeText"
                } else {
                    "共 $size · 点击允许或拒绝"
                }
            )
            .setSmallIcon(R.drawable.ic_stat_feisuo)
            .setAutoCancel(true)
            .addAction(
                Notification.Action.Builder(
                    null, getString(R.string.action_allow),
                    actionPending(ACTION_ALLOW, seq * 2),
                ).build(),
            )
            .addAction(
                Notification.Action.Builder(
                    null, getString(R.string.action_reject),
                    actionPending(ACTION_REJECT, seq * 2 + 1),
                ).build(),
            )
            .build()

        getSystemService(NotificationManager::class.java)
            ?.notify(APPROVAL_NOTIFICATION_ID_BASE + seq, n)
        Log.i(TAG, "收到审批请求: 来自 $from, $count 个文件, $size")
    }

    private fun resolveApproval(approvalId: String, allow: Boolean) {
        val hit = NativeBridge.respondApproval(approvalId, allow)
        Log.i(TAG, "审批 $approvalId -> ${if (allow) "允许" else "拒绝"}, 命中=$hit")
        if (!hit) {
            // 请求已过期(core 侧只等 60 秒)或已被处理过。
            // 必须说出来, 否则用户点了按钮却像没反应。
            Toast.makeText(
                this,
                "该请求已超时（等待超过 60 秒），请让对方重新发送",
                Toast.LENGTH_LONG,
            ).show()
        }
    }

    /** 在后台线程启动 core 引擎, 避免阻塞主线程 */
    private fun startEngineOnWorker() {
        Thread({
            val ctx = applicationContext
            try {
                FeisuoRuntime.ensureStarted(ctx)
                if (FeisuoRuntime.isEngineRunning()) {
                    Log.i(TAG, "core 引擎就绪, 自连待命中")
                    // 引擎是在后台线程晚于 onResume/onPause 起来的。若这期间
                    // App 已经退到后台或屏幕已灭，core 仍持有默认的活跃态 ——
                    // 必须按"前台 && 屏幕亮"补一遍，否则"待命但仍发组播"会耗电。
                    applyDesiredMode()
                    // 冷启动时 MainActivity.onResume 早于引擎就绪，那次快扫请求
                    // 会被跳过；引擎起来后补一次，否则"刚打开发现慢"只在首启出现。
                    if (FeisuoRuntime.appForeground && screenOn) {
                        runCatching { NativeBridge.requestFastScan(30) }
                    }
                    // 通知栏是用户判断"飞梭还开着吗"的唯一地方。
                    // 引擎起来之前只能写静态文案，现在把真实设备名补上去 ——
                    // 否则同一局域网里三台手机的通知长得一模一样。
                    cachedDeviceName = runCatching {
                        org.json.JSONObject(NativeBridge.configJson())
                            .optString("device_name")
                    }.getOrDefault("")
                    refreshPersistentNotification()
                    // 引擎就绪是"稍后重试"承诺的第一个兑现时机: 之前分享
                    // 失败而暂存下来的文件, 在这里补发。
                    runCatching { ShareDispatcher.retryPending(ctx) }
                        .onFailure { Log.w(TAG, "补发暂存文件失败: ${it.message}") }
                } else {
                    Log.e(TAG, "core 引擎未就绪: ${FeisuoRuntime.failedReason}")
                }
            } catch (e: Throwable) {
                Log.e(TAG, "启动 core 引擎异常: ${e.message}", e)
            }
        }, "feisuo-engine-boot").apply { isDaemon = true }.start()
    }

    /**
     * 在后台线程补发暂存文件。
     *
     * 网络恢复是第二个兑现时机: 分享时电脑离线是最常见的失败原因,
     * 等它重新出现在局域网里就该自动补发, 而不是让用户手动重新分享。
     */
    private fun retryPendingOnWorker() {
        Thread({
            if (!FeisuoRuntime.isEngineRunning()) return@Thread
            runCatching { ShareDispatcher.retryPending(applicationContext) }
                .onFailure { Log.w(TAG, "网络恢复后补发失败: ${it.message}") }
        }, "feisuo-share-retry").apply { isDaemon = true }.start()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // 审批的允许/拒绝走同一个 Service 的 action, 因为通知按钮的
        // PendingIntent 指向本服务最省事, 且不依赖用户是否装了启动器 Activity。
        if (intent != null &&
            (ACTION_ALLOW == intent.action || ACTION_REJECT == intent.action)
        ) {
            val id = intent.getStringExtra(EXTRA_APPROVAL_ID).orEmpty()
            if (id.isNotEmpty()) resolveApproval(id, ACTION_ALLOW == intent.action)
            return START_NOT_STICKY
        }
        // 通知权限刚授予 / 设备名刚改完: 重挂一次常驻通知。
        // onCreate 已经挂过一次，但那时可能还没有权限（通知被系统丢弃）。
        if (intent != null && ACTION_REFRESH == intent.action) {
            intent.getStringExtra(EXTRA_DEVICE_NAME)
                ?.takeIf { it.isNotBlank() }
                ?.let { cachedDeviceName = it }
            refreshPersistentNotification()
            return START_NOT_STICKY
        }
        if (intent != null && ACTION_SET_FOREGROUND == intent.action) {
            // 两条路径必须一致：companion 里已经写过一次静态标志，这里再读
            // intent 里的值，避免"参数存在但没人读"的假接口。
            FeisuoRuntime.appForeground = intent.getBooleanExtra(
                EXTRA_FOREGROUND, FeisuoRuntime.appForeground,
            )
            applyDesiredMode()
            return START_NOT_STICKY
        }
        if (intent != null && ACTION_STOP == intent.action) {
            Log.i(TAG, "收到停止指令, 结束守护服务")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                // API 24+ 起 stopForeground(int) 取代已废弃的 stopForeground(boolean)
                stopForeground(STOP_FOREGROUND_REMOVE)
            } else {
                @Suppress("DEPRECATION")
                stopForeground(true)
            }
            // 这里**只**摘通知并停服务; 真正停引擎放在 onDestroy 里做。
            // 用户点"停止"的语义是"这台设备从此不再出现在电脑的在线列表里",
            // 光 stopSelf() 达不到 —— 引擎还活着, UDP 心跳照发。
            stopSelf()
            return START_NOT_STICKY
        }
        // 通知已在 onCreate 挂好(必须早于 5 秒限制), 这里只做状态日志。
        Log.i(TAG, "前台服务已挂载通知，局域网服务运行中")
        return START_NOT_STICKY
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        Log.i(TAG, "任务被用户移除，停止守护服务与引擎")
        stopSelf()
        super.onTaskRemoved(rootIntent)
    }

    override fun onBind(intent: Intent?): IBinder? {
        return null
    }

    override fun onDestroy() {
        // 必须先停审批线程: 它循环调用 nativeNextApproval, 会一直占着
        // 引擎; 服务已销毁而线程还活着, 下一个服务实例起来时会多出一个消费者。
        // 必须最先执行：挡住 watcher 在 shutdown 唤醒后重新拿组播锁。
        beginStopping()
        approvalThread?.interrupt()
        approvalThread = null
        transferWatcher?.interrupt()
        transferWatcher = null
        // 唤醒锁必须在 stopSelf 的路径上同步释放，不能等 watcher 睡满 30 秒
        // 才醒来 —— 那段时间手机会一直被强制唤醒。
        releaseTransferLocks()
        unregisterScreenReceiver()
        unregisterNetworkCallback()
        releaseMulticastLock()
        // 必须真正停掉 core 引擎, 否则:
        //   1) 电脑侧仍能看到这台设备在线(UDP 心跳循环还在跑);
        //   2) 传输端口继续被占, 下次拉起服务会绑定失败。
        // 放在 onDestroy 而不是 ACTION_STOP 分支里, 是因为系统回收服务
        // (低内存/用户强停) 同样会走到这里, 引擎的生命周期归这个 Service 所有。
        FeisuoRuntime.shutdown()
        super.onDestroy()
        Log.i(TAG, "飞梭守护服务停止")
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.daemon_channel_name),
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                description = getString(R.string.daemon_channel_desc)
                setShowBadge(false)
            }
            // 审批通知必须用高优先级: 它要求用户在一分钟内做决定,
            // 静默渠道(Low/ MIN)下用户可能根本注意不到, 请求就直接超时了。
            val approval = NotificationChannel(
                ACTION_CHANNEL_ID,
                getString(R.string.approval_channel_name),
                NotificationManager.IMPORTANCE_HIGH
            ).apply {
                description = getString(R.string.approval_channel_desc)
                setShowBadge(true)
            }
            val nm = getSystemService(NotificationManager::class.java)
            nm?.createNotificationChannel(channel)
            nm?.createNotificationChannel(approval)
        }
    }

    private fun buildPersistentNotification(): Notification {
        // minSdk 已经是 26, Notification.Builder(context, channelId) 恒可用,
        // 旧的单参构造从 API 26 起已废弃, 没必要再保留分支。
        val builder = Notification.Builder(this, CHANNEL_ID)

        // 常驻通知必须给用户一个"关掉它"的出口，否则一旦自启就只能强行停止应用
        val stopIntent = Intent(this, FeisuoDaemonService::class.java).setAction(ACTION_STOP)
        val stopPendingIntent = PendingIntent.getService(
            this,
            1,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        // 旧实现直接用 getLaunchIntentForPackage 的返回值构造 PendingIntent，
        // 一旦应用没有 LAUNCHER 入口就得到 null Intent，
        // 用户点通知会触发 IntentSenderRecord.sendInner 里的 NPE 而崩溃。
        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)

        // 文案里带上**本机设备名**：局域网里同时开着两台手机时，
        // 只写"飞梭局域网互传已就绪"根本分不清通知属于哪一台。
        val contentText = if (cachedDeviceName.isNotBlank()) {
            getString(R.string.notification_text_named, cachedDeviceName)
        } else {
            getString(R.string.notification_text)
        }

        return builder
            .setContentTitle(getString(R.string.notification_title))
            .setContentText(contentText)
            // TODO: 工程补齐 res/drawable 后应替换为应用自有的单色矢量图标,
            //       框架内置图标在状态栏会被系统着色变形
            // 应用自有的纯白单色矢量图标。
            // 不能用框架内置的 stat_notify_sync: 它在部分 ROM 上会被裁切变形。
            .setSmallIcon(R.drawable.ic_stat_feisuo)
            .apply {
                if (launchIntent != null) {
                    setContentIntent(
                        PendingIntent.getActivity(
                            this@FeisuoDaemonService,
                            0,
                            launchIntent,
                            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                        )
                    )
                }
            }
            .addAction(
                Notification.Action.Builder(
                    null,
                    getString(R.string.action_stop_daemon),
                    stopPendingIntent
                ).build()
            )
            .setOngoing(true)
            .build()
    }

    /**
     * 用同一条 id 重挂常驻通知（内容变了而不重挂，用户看到的还是旧文案）。
     *
     * 从后台线程调用是安全的：`NotificationManager.notify` 不要求主线程，
     * 而引擎就绪后确实是在 worker 线程上读到设备名的。
     */
    private fun refreshPersistentNotification() {
        try {
            getSystemService(NotificationManager::class.java)
                ?.notify(NOTIFICATION_ID, buildPersistentNotification())
        } catch (e: Exception) {
            Log.w(TAG, "重挂常驻通知失败: ${e.message}")
        }
    }

    /**
     * 在监视器内进入销毁态：等在途的 `applyDesiredMode` 结束后再置位，
     * 之后所有模式切换都会被首行挡住，不会在释放锁之后重新拿锁。
     */
    @Synchronized
    private fun beginStopping() {
        stopping = true
    }

    /**
     * 按「前台 && 屏幕亮」算出目标模式。
     *
     * 只看 Activity 生命周期不够：锁屏时 onPause 未必立刻回调，而用户已经
     * 不在看界面了。屏幕亮灭由动态广播维护，两个维度叠加，任一不满足即待命。
     */
    @Synchronized
    private fun applyDesiredMode() {
        if (stopping) return
        if (!FeisuoRuntime.isEngineRunning()) return
        // 传输期强制活跃：这是性能窗口，接收文件时尤其不能还在省电模式。
        applyStandby(!transferActive && (!FeisuoRuntime.appForeground || !screenOn))
    }

    private fun registerScreenReceiver() {
        if (screenReceiver != null) return
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                screenOn = when (intent?.action) {
                    Intent.ACTION_SCREEN_ON -> true
                    Intent.ACTION_SCREEN_OFF -> false
                    else -> screenOn
                }
                applyDesiredMode()
            }
        }
        try {
            registerReceiver(receiver, IntentFilter(Intent.ACTION_SCREEN_ON).apply {
                addAction(Intent.ACTION_SCREEN_OFF)
            })
            screenReceiver = receiver
        } catch (e: Exception) {
            Log.w(TAG, "注册屏幕状态监听失败: ${e.message}")
        }
    }

    private fun unregisterScreenReceiver() {
        screenReceiver?.let { runCatching { unregisterReceiver(it) } }
        screenReceiver = null
    }

    /**
     * 传输期唤醒锁监听：阻塞在 core 的传输状态上，0↔1 跳变时开关锁。
     *
     * 这是**性能保障**而不是省电项：Doze 会在锁屏后挂起应用，没有 CPU 锁
     * 时大文件可能传到一半停住。Wi-Fi 锁同时保证射频维持高吞吐档。
     * 系统分享走的是独立 Activity，生命周期不经过 MainActivity，所以
     * 这个监听必须放在服务里、由 core 的事件驱动，不能挂在界面上。
     */
    private fun startTransferWatcher() {
        if (transferWatcher != null) return
        val t = Thread({
            var active = false
            while (!Thread.currentThread().isInterrupted) {
                // .so 还没加载完 / 引擎启动失败时，waitTransferActivity 会
                // 立刻返回 false。没有这个 sleep 就是 100% 空转占满一个核。
                if (!FeisuoRuntime.isEngineRunning()) {
                    try {
                        Thread.sleep(1000)
                    } catch (e: InterruptedException) {
                        break
                    }
                    continue
                }
                val now = try {
                    NativeBridge.waitTransferActivity(30_000, active)
                } catch (e: Throwable) {
                    Log.w(TAG, "读取传输状态失败: ${e.message}")
                    false
                }
                if (now != active) {
                    active = now
                    transferActive = now
                    transferActiveSinceMs = if (now) System.currentTimeMillis() else 0L
                    // 传输开始：从待命切回全量发现并重新拿组播锁；
                    // 传输结束：按前台/屏幕状态回到应得的模式。
                    applyDesiredMode()
                    if (active) acquireTransferLocks() else releaseTransferLocks()
                } else if (active && transferActiveSinceMs > 0 &&
                    System.currentTimeMillis() - transferActiveSinceMs > TRANSFER_HARD_LIMIT_MS
                ) {
                    // 终态事件可能因 core 内部 panic / 广播积压而丢失。
                    // 这里强制释放一次；若 core 仍报活跃，下一轮会重新拿锁，
                    // 真正的"僵尸 id"由 core 的 300 秒空闲剪枝清掉。因此这个
                    // 分支是续期兜底，不是"6 小时后一定不再活跃"的硬保证。
                    Log.w(TAG, "传输活跃超过硬上限，强制释放唤醒锁并回到待命")
                    active = false
                    transferActive = false
                    transferActiveSinceMs = 0L
                    applyDesiredMode()
                    releaseTransferLocks()
                }
            }
            transferActive = false
            transferActiveSinceMs = 0L
            releaseTransferLocks()
        }, "feisuo-transfer-watch").apply { isDaemon = true }
        transferWatcher = t
        t.start()
    }

    /** 唤醒锁带 6 小时硬上限：即使 core 意外不报结束，也不会永久绑住 CPU。 */
    @Synchronized
    private fun acquireTransferLocks() {
        if (transferWakeLock != null) return
        try {
            getSystemService(PowerManager::class.java)
                ?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "feisuo:transfer")
                ?.apply {
                    setReferenceCounted(false)
                    acquire(TimeUnit.HOURS.toMillis(6))
                }
                ?.let { transferWakeLock = it }
            // HIGH_PERF 自 API 34 起被废弃并自动降级到 LOW_LATENCY；
            // 直接在 29+ 用 LOW_LATENCY，老系统才退回 HIGH_PERF。
            val wifiMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            applicationContext.getSystemService(WifiManager::class.java)
                ?.createWifiLock(wifiMode, "feisuo:transfer")
                ?.apply {
                    setReferenceCounted(false)
                    acquire()
                }
                ?.let { transferWifiLock = it }
            Log.i(TAG, "传输开始：已获取 CPU 与 Wi-Fi 唤醒锁")
        } catch (e: Exception) {
            Log.w(TAG, "获取传输唤醒锁失败: ${e.message}")
        }
    }

    @Synchronized
    private fun releaseTransferLocks() {
        // onDestroy（主线程）与 watcher 线程可能同时走到这里；非引用计数锁
        // 重复 release 会抛 WakeLock under-locked，而 onDestroy 抛异常就是崩。
        transferWakeLock?.let { runCatching { if (it.isHeld) it.release() } }
        transferWakeLock = null
        transferWifiLock?.let { runCatching { if (it.isHeld) it.release() } }
        transferWifiLock = null
    }

    /**
     * 切换活跃 / 待命发现模式。
     *
     * 待命（App 退到后台或屏幕熄灭）时：
     *   - core 只向信任库里的已知端点每 10 秒单播一次，不发组播/广播；
     *   - 这里释放 MulticastLock，Wi-Fi 网卡得以过滤组播、进入深睡 ——
     *     这是待命期最大的省电项。
     * 活跃时反过来：core 恢复全量组播发现，这里重新拿锁。
     *
     * 接收循环从不关闭，单播 Probe 仍会被应答，所以已配对电脑仍能发现本机。
     */
    @Synchronized
    private fun applyStandby(value: Boolean) {
        // 第二道闸：将来若有新入口绕过 applyDesiredMode 直接调到这里，
        // 也不能在销毁后把锁拿回来。
        if (stopping) return
        val changed = standby != value
        standby = value
        if (!FeisuoRuntime.setDiscoveryStandby(value) && FeisuoRuntime.isEngineRunning()) {
            Log.w(TAG, "core 未确认待命模式切换，Kotlin 与 core 状态可能分叉")
        }
        // 不能只按 `standby` 标志做幂等：冷启动时标志初值就是 false，
        // 逻辑上"已经是活跃"，但物理上组播锁还没拿。每次调用都对齐一次
        // 物理状态，acquire/release 自己会做 isHeld 检查，代价可以忽略。
        if (value) {
            releaseMulticastLock()
            if (changed) Log.i(TAG, "进入待命模式：已释放组播锁，仅向已配对设备单播保活")
        } else {
            acquireMulticastLock()
            if (changed) Log.i(TAG, "进入活跃发现模式：已重新获取组播锁，恢复全量发现")
        }
    }

    @Synchronized
    private fun acquireMulticastLock() {
        // 第三道闸：销毁流程里绝不能再新建组播锁。
        if (stopping) return
        // 网络刚恢复时 Wi-Fi 可能还没关联完；失败不致命，
        // NetworkCallback.onAvailable 会在关联完成后再试一次。
        if (multicastLock?.isHeld == true) {
            return
        }
        try {
            val wifiManager = applicationContext.getSystemService(WifiManager::class.java) ?: return
            multicastLock = wifiManager.createMulticastLock("FeisuoMulticastLock").apply {
                setReferenceCounted(true)
                acquire()
            }
            Log.i(TAG, "Wi-Fi 组播锁已成功获取")
        } catch (e: Exception) {
            Log.w(TAG, "获取组播锁失败, 等待网络恢复后重试: ${e.message}")
        }
    }

    @Synchronized
    private fun releaseMulticastLock() {
        multicastLock?.let {
            if (it.isHeld) {
                it.release()
                Log.i(TAG, "Wi-Fi 组播锁已释放")
            }
        }
        multicastLock = null
    }

    /**
     * 监听网络可用性: 网络一旦恢复就重新获取组播锁并提示 Rust 核心重连，
     * 避免"息屏 / 切换 Wi-Fi 之后局域网自连永久失效"。
     */
    private fun registerNetworkCallback() {
        if (networkCallback != null) return
        try {
            val connectivityManager = getSystemService(ConnectivityManager::class.java) ?: return
            val callback = object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    Log.i(TAG, "网络可用: $network, ${if (standby) "待命模式不重取组播锁" else "重新确认组播锁"}")
                    if (FeisuoRuntime.isEngineRunning()) {
                        // 交给统一状态机：待命时不会碰锁，活跃时才拿。
                        applyDesiredMode()
                        // 电脑大概率是刚重新出现在局域网里, 把上次分享失败
                        // 而暂存的文件补发出去。
                        retryPendingOnWorker()
                    } else {
                        // 引擎没起来（或启动失败）时绝不能顺手拿锁 ——
                        // 那样没有任何人会在后面释放它。
                        releaseMulticastLock()
                    }
                }

                override fun onLost(network: Network) {
                    Log.w(TAG, "网络断开: $network")
                }
            }
            val request = NetworkRequest.Builder()
                .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .build()
            connectivityManager.registerNetworkCallback(request, callback)
            networkCallback = callback
            Log.i(TAG, "已注册网络状态监听")
        } catch (e: Exception) {
            Log.w(TAG, "注册网络监听失败: ${e.message}")
        }
    }

    private fun unregisterNetworkCallback() {
        val callback = networkCallback ?: return
        try {
            getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(callback)
        } catch (e: Exception) {
            Log.w(TAG, "注销网络监听失败: ${e.message}")
        }
        networkCallback = null
    }
}
