set -eu
tmp=$(mktemp -d)
export DB_PATH="$tmp/preview.sqlite" LAB_ADDR=127.0.0.1:19787
target/debug/hotbrown &
pid=$!
trap 'kill "$pid" || true; rm -rf "$tmp"' EXIT
sleep 1
kill -0 "$pid"
for size in 1250,860 390,844; do
  chromium --headless --disable-gpu --user-data-dir="$tmp/browser" --window-size="$size" --virtual-time-budget=2000 --screenshot="$PWD/target/lab-$size.png" "http://$LAB_ADDR/journal"
done
