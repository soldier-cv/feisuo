import { nextTick, ref } from "vue";

export const modalStack = ref<HTMLElement[]>([]);
let lastDialogOpener: HTMLElement | null = null;

function focusFirstInDialog(dialog: HTMLElement) {
  const first = dialog.querySelector<HTMLElement>(
    "[autofocus], input:not([type=hidden]):not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex='-1'])"
  );
  (first ?? dialog).focus({ preventScroll: true });
}

export const vModalFocus = {
  mounted(el: HTMLElement) {
    if (modalStack.value.length === 0) {
      lastDialogOpener = document.activeElement as HTMLElement | null;
    }
    modalStack.value = [...modalStack.value, el];
    nextTick(() => focusFirstInDialog(el));
  },
  unmounted(el: HTMLElement) {
    modalStack.value = modalStack.value.filter((m) => m !== el);
    if (modalStack.value.length === 0) {
      lastDialogOpener?.focus({ preventScroll: true });
      lastDialogOpener = null;
    }
  },
};

export const vKeyActivate = {
  mounted(el: HTMLElement) {
    el.addEventListener("keydown", (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.target !== el) return;
      if (e.key !== "Enter" && e.key !== " " && e.key !== "Spacebar") return;
      e.preventDefault();
      e.stopPropagation();
      el.click();
    });
  },
};
