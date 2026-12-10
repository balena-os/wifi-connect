#!/usr/bin/env bash

export DBUS_SYSTEM_BUS_ADDRESS=unix:path=/host/run/dbus/system_bus_socket

# Optional step - it takes couple of seconds (or longer) to establish a WiFi connection
# sometimes. In this case, following checks will fail and wifi-connect
# will be launched even if the device will be able to connect to a WiFi network.
# If this is your case, you can wait for a while and then check for the connection.
# sleep 15

# Choose a condition for running WiFi Connect according to your use case:

# 1. Is there a default gateway?
# ip route | grep default

# 2. Is there Internet connectivity?
# nmcli -t g | grep full

# 3. Is there Internet connectivity via a google ping?
# wget --spider http://google.com 2>&1

# 4. Is there an active WiFi connection?
has_connection() {
    iwgetid -r
}

# Run WiFi Connect in its own process group, so that anything it leaves behind
# when it dies abnormally (e.g. dnsmasq) can be cleaned up, and forward stop
# signals to it so it can tear down the hotspot itself.
run_wifi_connect() {
    set -m
    ./wifi-connect &
    wifi_connect_pid=$!
    set +m
    # A stop signal that arrived before the PID was known was not forwarded
    if [ -n "$stopping" ]; then
        kill -TERM "$wifi_connect_pid" 2>/dev/null
    fi

    wait "$wifi_connect_pid"
    status=$?
    # A forwarded signal interrupts wait: keep waiting for the real exit status
    while kill -0 "$wifi_connect_pid" 2>/dev/null; do
        wait "$wifi_connect_pid"
        status=$?
    done

    kill -TERM -- "-$wifi_connect_pid" 2>/dev/null
    wifi_connect_pid=
    return "$status"
}

stopping=
wifi_connect_pid=
trap 'stopping=1; [ -n "$wifi_connect_pid" ] && kill -TERM "$wifi_connect_pid" 2>/dev/null' TERM INT

# WiFi Connect exits with 0 once connected, on timeout or when asked to stop.
# Restart it if it is killed by a signal (crash, abort or OOM kill), so a single
# crash cannot leave the device with neither WiFi nor a portal. Other non-zero
# exits are errors that may be permanent (e.g. no WiFi device), so retry those a
# few times and then carry on to the application.
error_restarts_allowed=5
error_restarts=0

while [ -z "$stopping" ]; do
    if has_connection; then
        printf 'Skipping WiFi Connect\n'
        break
    fi

    printf 'Starting WiFi Connect\n'
    run_wifi_connect
    status=$?

    if [ "$status" -eq 0 ] || [ -n "$stopping" ]; then
        break
    fi

    if [ "$status" -le 128 ]; then
        error_restarts=$((error_restarts + 1))
        if [ "$error_restarts" -gt "$error_restarts_allowed" ]; then
            printf 'WiFi Connect failed with status %s, giving up\n' "$status"
            break
        fi
    fi

    printf 'WiFi Connect exited with status %s, restarting in 5 seconds\n' "$status"
    # Run sleep in the background so a stop signal interrupts the wait
    sleep 5 &
    wait $!
done

trap - TERM INT

if [ -n "$stopping" ]; then
    exit 0
fi

# Start your application here.
sleep infinity
