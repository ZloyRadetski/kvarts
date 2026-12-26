#!/bin/sh
# A pretend Wi-Fi for the test VM: two virtual cards, "Kvarts-Test" (password testpass123) on one, NetworkManager
# on the other. Gone after a reboot. Needs networkmanager, hostapd and dnsmasq in the VM. From the host:
#   ./vm/ssh.sh sudo sh -s < vm/wifi-test.sh
set -e
printf '[main]\ndns=none\n[keyfile]\nunmanaged-devices=interface-name:en*;interface-name:wlan1\n' > /etc/NetworkManager/conf.d/10-kvarts-vm.conf
modprobe mac80211_hwsim radios=2
sleep 2
mkdir -p /run/kvarts-wifi
printf 'interface=wlan1\nssid=Kvarts-Test\nchannel=1\nhw_mode=g\nwpa=2\nwpa_key_mgmt=WPA-PSK\nrsn_pairwise=CCMP\nwpa_passphrase=testpass123\n' > /run/kvarts-wifi/hostapd.conf
systemd-run --unit=kvtest-hostapd hostapd /run/kvarts-wifi/hostapd.conf
sleep 2
ip addr add 10.77.0.1/24 dev wlan1
systemd-run --unit=kvtest-dhcp dnsmasq --keep-in-foreground --conf-file=/dev/null --port=0 --interface=wlan1 --bind-interfaces --dhcp-range=10.77.0.10,10.77.0.50,1h
systemctl start NetworkManager
sleep 5
nmcli -t -f DEVICE,TYPE,STATE dev
