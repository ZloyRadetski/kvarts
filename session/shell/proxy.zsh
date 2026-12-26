# Kvarts system proxy for zsh. Installed by Settings -> Proxy -> "Install terminal integration".
# Before every prompt: if kvarts-netd rewrote $XDG_RUNTIME_DIR/kvarts/proxy.env, source it (a stat without a fork).
zmodload -F zsh/stat b:zstat 2>/dev/null
__kvarts_proxy_sync() {
  local f="${XDG_RUNTIME_DIR:-/run/user/$UID}/kvarts/proxy.env"
  local -A st
  # netd replaces the file by renaming a new one over it, so the inode changes with every write
  zstat -H st -- "$f" 2>/dev/null || return 0
  local stamp="${st[ino]} ${st[mtime]} ${st[size]}"
  [[ "$stamp" == "${__kvarts_proxy_stamp-}" ]] && return 0
  typeset -g __kvarts_proxy_stamp="$stamp"
  . "$f"
}
autoload -Uz add-zsh-hook
add-zsh-hook -d precmd __kvarts_proxy_sync 2>/dev/null
add-zsh-hook precmd __kvarts_proxy_sync
__kvarts_proxy_sync
