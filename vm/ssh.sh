#!/bin/bash
# ssh into the test VM: vm/ssh.sh [command...]
exec ssh -i ~/vm/id_kvarts -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR kv@127.0.0.1 "$@"
