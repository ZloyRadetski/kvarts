# Kvarts system proxy for fish. Installed by Settings -> Proxy -> "Install terminal integration".
# Before every prompt: if kvarts-netd rewrote $XDG_RUNTIME_DIR/kvarts/proxy.fish, source it.
function __kvarts_proxy_sync --on-event fish_prompt
    set -l dir $XDG_RUNTIME_DIR
    test -n "$dir"; or set dir /run/user/(id -u)
    set -l f $dir/kvarts/proxy.fish
    set -l m (stat -c '%i %y' $f 2>/dev/null)
    or return 0
    test "$m" = "$__kvarts_proxy_stamp"; and return 0
    set -g __kvarts_proxy_stamp $m
    source $f
end
__kvarts_proxy_sync
