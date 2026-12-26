# Kvarts system proxy for bash. Installed by Settings -> Proxy -> "Install terminal integration".
# Before every prompt: if kvarts-netd rewrote $XDG_RUNTIME_DIR/kvarts/proxy.env, source it, so a terminal that was
# open before the change gets the new proxy (or loses it) at its next prompt.
__kvarts_proxy_sync() {
  local f="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/kvarts/proxy.env" m
  m=$(stat -c '%i %y' "$f" 2>/dev/null) || return 0
  [ "$m" = "${__kvarts_proxy_stamp-}" ] && return 0
  __kvarts_proxy_stamp=$m
  . "$f"
}
case "$(declare -p PROMPT_COMMAND 2>/dev/null)" in
  "declare -a"*) [[ " ${PROMPT_COMMAND[*]} " == *" __kvarts_proxy_sync "* ]] || PROMPT_COMMAND=(__kvarts_proxy_sync "${PROMPT_COMMAND[@]}") ;;
  *) case ";${PROMPT_COMMAND-};" in *";__kvarts_proxy_sync;"*) ;; *) PROMPT_COMMAND="__kvarts_proxy_sync${PROMPT_COMMAND:+;$PROMPT_COMMAND}" ;; esac ;;
esac
__kvarts_proxy_sync
