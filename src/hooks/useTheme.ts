import { useEffect } from "react";

import { applyMode, applyTheme, resolveTheme, watchSystemTheme } from "@/lib/theme";
import type { StatsMode, Theme } from "@/lib/types";

/**
 * 把设置里的明暗偏好落到 `<html data-theme>`、统计口径落到 `<html data-mode>`。
 *
 * 选「跟随系统」时会订阅系统外观变化，用户不改设置也能跟着 macOS/Windows 切换。
 */
export function useTheme(theme: Theme, mode: StatsMode): void {
  useEffect(() => {
    applyTheme(resolveTheme(theme));
    applyMode(mode);
    if (theme !== "system") return;
    return watchSystemTheme(applyTheme);
  }, [theme, mode]);
}
