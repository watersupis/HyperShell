/**
 * One line of shell that teaches a remote bash or zsh to report the command it
 * is about to run as an OSC 0 title, and to restore `user@host: cwd` when the
 * prompt comes back. HyperShell writes this into an SSH session right after it
 * connects, which is why every constraint below matters:
 *
 * - It must be ONE line. The pty sees it as typed input; a newline would run
 *   half a statement.
 * - It starts with a space so a remote with HISTCONTROL=ignorespace|ignoreboth
 *   (the Debian/Ubuntu default) keeps it out of shell history.
 * - It is guarded by __HS_SI so reconnects and manual re-runs are no-ops.
 * - It appends to PROMPT_COMMAND and refuses to install at all if the user
 *   already has a DEBUG trap — clobbering someone's prompt is worse than
 *   showing a stale tab title.
 * - POSIX-compatible shells that are neither bash nor zsh simply match neither
 *   `VERSION` guard and install nothing; fish and csh will emit a syntax error,
 *   since this line is not valid syntax for them.
 * - The probe disables tty echo before the long bootstrap is sent, avoiding
 *   an unreliable wrapped-line erase based on guessed prompt width.
 */
const BOOTSTRAP = [
  'if [ -z "${__HS_SI:-}" ]; then',
  '__HS_SI=1;',
  // Color the existing shell prompt, then reset before the command line is
  // entered. Bash's \[...\] markers keep readline's cursor positioning correct.
  'if [ -n "${ZSH_VERSION:-}" ] && [ -z "${__HS_PROMPT_STYLE:-}" ]; then __HS_PROMPT_STYLE=1; PS1="%F{cyan}%B${PS1}%b%f"; fi;',
  'if [ -n "${BASH_VERSION:-}" ] && [ -z "${__HS_PROMPT_STYLE:-}" ]; then __HS_PROMPT_STYLE=1; PS1="\\[\\e[1;36m\\]${PS1}\\[\\e[0m\\]"; fi;',
  'if [ -n "${ZSH_VERSION:-}" ]; then',
  'autoload -Uz add-zsh-hook;',
  `__hs_pre() { printf '\\033]0;%s\\007' "\${1%% *}"; };`,
  `__hs_post() { printf '\\033]0;%s@%s: %s\\007' "\${USER}" "\${HOST%%.*}" "\${PWD/#$HOME/~}"; printf '\\033]7;file://%s\\007' "\${PWD}"; };`,
  'add-zsh-hook preexec __hs_pre;',
  'add-zsh-hook precmd __hs_post;',
  'elif [ -n "${BASH_VERSION:-}" ] && [ -z "$(trap -p DEBUG)" ]; then',
  `__hs_pre() { case "$BASH_COMMAND" in __hs_post*) return;; esac; printf '\\033]0;%s\\007' "\${BASH_COMMAND%% *}"; };`,
  `__hs_post() { printf '\\033]0;%s@%s: %s\\007' "\${USER}" "\${HOSTNAME%%.*}" "\${PWD/#$HOME/~}"; printf '\\033]7;file://%s\\007' "\${PWD}"; };`,
  "trap '__hs_pre' DEBUG;",
  'case "$PROMPT_COMMAND" in *"__hs_post"*) ;; *) __hs_prompt_command="$PROMPT_COMMAND"; while [ -n "$__hs_prompt_command" ]; do case "${__hs_prompt_command: -1}" in ";"|[[:space:]]) __hs_prompt_command="${__hs_prompt_command%?}";; *) break;; esac; done; PROMPT_COMMAND="${__hs_prompt_command:+$__hs_prompt_command;}__hs_post"; unset __hs_prompt_command;; esac;',
  'fi;',
  'fi'
].join(" ");

// eslint-disable-next-line no-control-regex -- stripping terminal escapes is the purpose of this pattern
const OSC_SEQUENCE = /\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g;
// eslint-disable-next-line no-control-regex -- stripping terminal escapes is the purpose of this pattern
const CSI_SEQUENCE = /\x1b\[[0-9;?]*[ -/]*[@-~]/g;
// eslint-disable-next-line no-control-regex -- stripping terminal escapes is the purpose of this pattern
const SIMPLE_ESCAPE = /\x1b[@-Z\\-_]/g;

/**
 * True when the tail of a session's output looks like a shell sitting at a
 * prompt: after stripping escape sequences, the last visible output does not
 * end with a newline. MOTD lines and banners end with one; prompts never do.
 * This is what makes the injection single-echo: writing before the prompt
 * lands the line in the login tty (canonical echo) AND in the line editor's
 * redraw — two copies, and the self-erase only measures one.
 */
export function looksLikePrompt(tail: string): boolean {
  const visible = tail
    .replace(OSC_SEQUENCE, "")
    .replace(CSI_SEQUENCE, "")
    .replace(SIMPLE_ESCAPE, "")
    // eslint-disable-next-line no-control-regex -- stripping terminal escapes is the purpose of this pattern
    .replace(/\x07/g, "")
    .replace(/[ \t]+$/, "");
  if (visible.length === 0) {
    return false;
  }
  return !visible.endsWith("\n") && !visible.endsWith("\r");
}

/**
 * Emitted by the probe when a real shell executes it. Contains raw control
 * bytes (ESC, BEL) that can only come from printf running — the probe's own
 * echo shows the literal text `\033]777;...` (backslashes, not control
 * characters), so watching for these bytes cannot false-positive on echo.
 * OSC 777 with an unknown payload is ignored by xterm.js: nothing renders.
 */
export const SHELL_INTEGRATION_PROBE_MARKER = "\u001b]777;hs-probe\u0007";

/**
 * A one-row, self-erasing handshake typed before the real bootstrap. Injection
 * is typing into a tty whose reader we cannot know: mid-init the line lands in
 * the login tty's canonical buffer AND the line editor's redraw (two echoes),
 * or feeds an interactive question like oh-my-zsh's "update? [Y/n]" — and no
 * quiet-window or prompt-shape heuristic can tell those apart from a real
 * prompt. So the big line is only written after this probe's marker bytes come
 * back, which proves a shell is executing typed lines at a prompt. The
 * It saves the existing tty mode and disables echo before returning the
 * marker. The bootstrap restores that exact mode after installing hooks.
 */
export function buildShellIntegrationProbe(): string {
  return " __HS_TTY_STATE=$(stty -g 2>/dev/null); if [ -n \"$__HS_TTY_STATE\" ]; then stty -echo; fi; printf '\\033]777;hs-probe\\007\\033[2A\\r\\033[J'\r";
}

const DEFAULT_COLS = 80;

/** Widths this small are tty glitches, not real terminals — don't divide by them. */
const MIN_PLAUSIBLE_COLS = 10;

/** Upper bound keeps the row count two digits, which the length estimate assumes. */
const MAX_ERASE_ROWS = 99;

function eraseSuffix(rows: number): string {
  return `; printf '\\033[${rows}A\\r\\033[J'`;
}

export function buildShellIntegrationBootstrap(cols = DEFAULT_COLS): string {
  const effectiveCols = cols >= MIN_PLAUSIBLE_COLS ? cols : DEFAULT_COLS;
  // Echoed characters: leading space + body + the suffix itself (estimated at
  // its widest, two row digits). The extra rows absorb prompt width and small
  // PTY resize races between the renderer's fit and SSH input echo.
  const restoreTtyMode = '; if [ -n "$__HS_TTY_STATE" ]; then stty "$__HS_TTY_STATE" 2>/dev/null; unset __HS_TTY_STATE; fi';
  const echoedLength =
    1 + BOOTSTRAP.length + restoreTtyMode.length + eraseSuffix(MAX_ERASE_ROWS).length;
  const rows = Math.min(
    MAX_ERASE_ROWS,
    Math.floor(echoedLength / effectiveCols) + 4
  );
  return ` ${BOOTSTRAP}${restoreTtyMode}${eraseSuffix(rows)}\r`;
}
