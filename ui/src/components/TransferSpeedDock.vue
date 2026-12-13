<template>
  <footer
    v-if="activeProgress"
    class="desktop-speed-dock"
    :class="{
      failed: activeProgress.settled === 'failed' || activeProgress.settled === 'cancelled',
      'is-expanded': expanded,
    }"
  >
    <div v-if="expanded && cards.length > 0" class="speed-dock-queue">
      <div
        v-for="task in cards"
        :key="'dock-' + task.transfer_id"
        class="dock-queue-row"
        :class="{ 'is-settled': !!task.settled }"
      >
        <span class="dock-queue-dir" :class="task.direction === 'Receive' ? 'recv' : 'send'">
          <i :class="task.direction === 'Receive' ? 'ph-bold ph-arrow-down-left' : 'ph-bold ph-arrow-up-right'"></i>
          {{ task.direction === 'Receive' ? '接收' : '发送' }}
        </span>
        <span class="dock-queue-peer" :title="task.peer_device_name">{{ task.peer_device_name || '对方设备' }}</span>
        <span class="dock-queue-name" :title="task.current_file">{{ task.current_file }}</span>
        <span class="dock-queue-pct">{{ Math.round(task.progress_percent) }}%</span>
        <span class="dock-queue-speed">
          {{ task.settled ? (task.settled === 'ok' ? '已完成' : task.settled === 'cancelled' ? '已取消' : '失败') : task.speedFormatted }}
        </span>
        <span v-if="!task.settled && etaOf(task)" class="dock-queue-eta">{{ etaOf(task) }}</span>
        <button
          v-if="!task.settled"
          type="button"
          class="dock-queue-btn danger"
          @click.stop="$emit('cancel', task.transfer_id)"
        >
          取消
        </button>
        <button
          v-else-if="task.settled === 'ok' && task.direction === 'Receive'"
          type="button"
          class="dock-queue-btn"
          @click.stop="$emit('open-folder')"
        >
          打开目录
        </button>
      </div>
    </div>

    <div class="speed-dock-meta">
      <button
        type="button"
        class="speed-file-title"
        title="展开或收起传输队列"
        @click="$emit('toggle-expanded')"
      >
        <i
          class="ph-bold"
          :class="activeProgress.settled ? (activeProgress.settled === 'ok' ? 'ph-check' : 'ph-warning') : 'ph-arrows-clockwise spinning'"
        ></i>
        <span class="speed-dock-dir-label">{{ label }}</span>
        <span v-if="activeProgress.peer_device_name" class="speed-dock-peer">{{ activeProgress.peer_device_name }}</span>
        <strong :title="activeProgress.current_file">{{ activeProgress.current_file }}</strong>
      </button>
      <div class="speed-dock-actions">
        <span class="speed-dock-pct">{{ Math.round(activeProgress.progress_percent) }}%</span>
        <span class="speed-bandwidth-rate">{{ activeProgress.speedFormatted }}</span>
        <span v-if="!activeProgress.settled && activeEta" class="speed-dock-eta">{{ activeEta }}</span>
        <button
          type="button"
          class="speed-dock-list-btn"
          :aria-expanded="expanded"
          title="展开/收起队列"
          @click.stop="$emit('toggle-expanded')"
        >
          <i :class="expanded ? 'ph ph-caret-down' : 'ph ph-caret-up'"></i>
          队列 ({{ cards.length }})
        </button>
        <button
          type="button"
          class="speed-dock-list-btn"
          title="打开任务详情窗口"
          @click.stop="$emit('open-modal')"
        >
          <i class="ph ph-list-dashes"></i>
          详情
        </button>
        <button
          v-if="activeProgress.settled === 'ok' && activeProgress.direction === 'Receive'"
          type="button"
          class="speed-dock-list-btn"
          title="打开本机收件箱目录"
          @click.stop="$emit('open-folder')"
        >
          <i class="ph ph-folder-open"></i>
          打开目录
        </button>
        <button
          v-if="!activeProgress.settled"
          type="button"
          class="speed-dock-cancel-btn"
          title="取消当前传输"
          @click.stop="$emit('cancel')"
        >
          取消
        </button>
      </div>
    </div>
    <div class="speed-dock-track">
      <div class="speed-dock-fill" :style="{ transform: `scaleX(${activeProgress.progress_percent / 100})` }"></div>
    </div>
  </footer>
</template>

<script setup lang="ts">
export interface SpeedDockTask {
  transfer_id: string;
  current_file: string;
  direction: "Send" | "Receive";
  progress_percent: number;
  speed_bytes_per_sec: number;
  speedFormatted: string;
  bytes_transferred: number;
  total_bytes: number;
  peer_device_name: string;
  settled: "ok" | "failed" | "cancelled" | null;
}

defineProps<{
  activeProgress: SpeedDockTask | null;
  cards: SpeedDockTask[];
  expanded: boolean;
  label: string;
  activeEta: string;
  etaOf: (task: SpeedDockTask) => string;
}>();

defineEmits<{
  (e: "toggle-expanded"): void;
  (e: "open-modal"): void;
  (e: "open-folder"): void;
  (e: "cancel", transferId?: string): void;
}>();
</script>

<style scoped>
.desktop-speed-dock {
  min-height: 52px;
  background: var(--bg-sidebar);
  border-top: 1px solid var(--border-subtle);
  padding: 8px 16px;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 6px;
}
.desktop-speed-dock.failed .speed-bandwidth-rate { color: var(--danger-text); }
.desktop-speed-dock.failed .speed-dock-fill { background: var(--danger); }
.speed-dock-queue {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 156px;
  overflow-y: auto;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border-subtle);
}
.dock-queue-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  border-radius: var(--radius-sm);
  background: var(--bg-card);
  border: 1px solid var(--border-subtle);
  font-size: var(--fs-caption);
  min-width: 0;
}
.dock-queue-row.is-settled { opacity: 0.82; }
.dock-queue-dir {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-weight: 700;
  flex-shrink: 0;
}
.dock-queue-dir.send { color: var(--info-text); }
.dock-queue-dir.recv { color: var(--success-text); }
.dock-queue-peer {
  color: var(--text-secondary);
  max-width: 12ch;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex-shrink: 0;
}
.dock-queue-name {
  flex: 1;
  min-width: 0;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.dock-queue-pct,
.dock-queue-speed,
.dock-queue-eta,
.speed-dock-pct,
.speed-dock-eta {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}
.dock-queue-pct,
.speed-dock-pct { color: var(--text-primary); font-weight: 600; }
.dock-queue-speed { color: var(--accent-text); font-family: var(--font-mono); }
.dock-queue-eta,
.speed-dock-eta { color: var(--text-secondary); font-size: var(--fs-caption); }
.dock-queue-btn {
  border: 1px solid var(--border-subtle);
  background: transparent;
  color: var(--text-secondary);
  border-radius: var(--radius-sm);
  padding: 1px 6px;
  font-size: var(--fs-caption);
  font-family: inherit;
  cursor: pointer;
  flex-shrink: 0;
}
.dock-queue-btn:hover { background: var(--bg-hover-soft); color: var(--text-primary); }
.dock-queue-btn.danger { color: var(--danger-text); border-color: var(--danger-border); }
.dock-queue-btn.danger:hover { background: var(--danger-solid); color: var(--text-on-solid); }
.speed-dock-meta { display: flex; justify-content: space-between; font-size: var(--fs-label); gap: 16px; }
.speed-file-title {
  border: none;
  background: transparent;
  padding: 0;
  font: inherit;
  text-align: left;
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--text-secondary);
  min-width: 0;
  cursor: pointer;
}
.speed-file-title strong {
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 46ch;
}
.speed-dock-dir-label { flex-shrink: 0; color: var(--text-secondary); }
.speed-dock-peer {
  flex-shrink: 0;
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  border: 1px solid var(--border-subtle);
  color: var(--text-primary);
  font-size: var(--fs-caption);
  max-width: 16ch;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.speed-bandwidth-rate {
  color: var(--accent-text);
  font-family: var(--font-mono);
  font-size: var(--fs-body);
  font-weight: 700;
  flex-shrink: 0;
}
.speed-dock-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.speed-dock-list-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  background: var(--bg-card);
  color: var(--text-secondary);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
  padding: 2px 8px;
  font-size: var(--fs-caption);
  font-family: inherit;
  cursor: pointer;
}
.speed-dock-list-btn:hover { background: var(--bg-card-hover); color: var(--text-primary); }
.speed-dock-cancel-btn {
  background: transparent;
  color: var(--danger-text);
  border: 1px solid var(--danger-border);
  border-radius: var(--radius-sm);
  padding: 1px 8px;
  font-size: var(--fs-caption);
  cursor: pointer;
  line-height: 18px;
  transition: all 0.15s ease;
}
.speed-dock-cancel-btn:hover { background: var(--danger-solid); color: var(--text-on-solid); }
.speed-dock-track {
  height: 4px;
  background: var(--track-bg);
  border-radius: var(--radius-pill);
  overflow: hidden;
}
.speed-dock-fill {
  height: 100%;
  width: 100%;
  background: var(--accent);
  transform-origin: left center;
  transform: scaleX(0);
  transition: transform 0.12s linear;
}
</style>
