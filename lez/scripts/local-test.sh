#!/bin/bash
# Reproduce the local LEZ v0.4 test of the age program (2026-11-28), on a standalone sequencer
# (no Bedrock: events need finality and are not checked here — receipts are).
# Needs: LEZ v0.4.0 built (sequencer_service with --features standalone, wallet), r0vm 3.1.0
# (rzup install r0vm 3.1.0), and this workspace built (cargo build --release -p undergrowth-age-methods,
# cargo build --release -p undergrowth_age_core --example msg).
set -eu
LEZ=${LEZ:-$HOME/lez-work/lez}; W=${W:-/tmp/ug-lez}; HERE=$(cd "$(dirname "$0")/.." && pwd)
R0=$(dirname "$(find ~/.risc0 -name r0vm -type f | head -1)")
SEQ=$LEZ/target/release/sequencer_service; WB=$LEZ/target/release/wallet; MSG=$HERE/target/release/examples/msg
BIN=$HERE/target/riscv-guest/undergrowth-age-methods/undergrowth-age-guest/riscv32im-risc0-zkvm-elf/release/undergrowth_age.bin
export LEE_WALLET_HOME_DIR=$W/wallet NSSA_WALLET_HOME_DIR=$W/wallet LEE_WALLET_PASSWORD="" SEQUENCER_URL=http://127.0.0.1:3140
rm -rf "$W"; mkdir -p "$W/wallet"
$SEQ setup $W/seq-home --config $LEZ/lez/sequencer/service/networks/local.json \
  --funding-public-key 2e03b2eff5a45478e7e79668d2a146cf2c5c7925bce927f2b1c67f2ab4fc0d26 --create-channel >/dev/null
(cd $LEZ && RISC0_SERVER_PATH=$R0/r0vm PATH=$R0:$PATH RISC0_DEV_MODE=1 setsid $SEQ start $W/seq-home --rpc-listen-address 127.0.0.1:3140 > $W/seq.log 2>&1 &)
until curl -sf -X POST $SEQUENCER_URL -H 'Content-Type: application/json' -d '{"jsonrpc":"2.0","method":"getLastBlockId","params":[],"id":1}' >/dev/null; do sleep 2; done
python3 -c 'import json,sys; c=json.load(open(sys.argv[1])); c["sequencer"]["sequencer_addr"]=sys.argv[3]; json.dump(c,open(sys.argv[2],"w"))' \
  $LEZ/lez/wallet/configs/debug/wallet_config.json $W/wallet/wallet_config.json $SEQUENCER_URL
PAYER=$($WB account import public --secret 7f273098f25b71e6c005a9519f2678da8d1c7f01f6a27778e2d9948abdf901fb | grep -o 'Public/[A-Za-z0-9]*')
for n in player hdr s1 s2 s3 s4; do $WB account new public --label $n >/dev/null; done
$WB auth-transfer send --from $PAYER --to player --amount 1000000000 >/dev/null
PROG=$($WB program-loader deploy --elf $BIN --header hdr --segments s1 s2 s3 s4 --payer $PAYER | grep -o 'Header account id: [A-Za-z0-9]*' | cut -d' ' -f4)
echo "program $PROG"
WORLD=$(echo -n "undergrowth lez test $(date +%s)" | sha256sum | cut -c1-64); START=$(( ($(date +%s) + 60) * 1000 ))
rcpt() { curl -s -X POST $SEQUENCER_URL -H 'Content-Type: application/json' -d "{\"jsonrpc\":\"2.0\",\"method\":\"getTransactionReceipt\",\"params\":[\"$1\"],\"id\":1}"; }
T="$WORLD $START 120000 30000 5"; SEED=$($MSG seed $T)
send() { tx=$($WB program call --program $PROG --message-hex "$1" --to player:sign --actor pda:0x$SEED | grep -o 'hash is [0-9a-f]*' | head -1 | cut -d' ' -f3); echo "$2 → $(rcpt $tx)"; }
echo '{"entry":"a signed game entry goes here"}' > $W/entry.json
send "$($MSG create-age $T)" "create age"
send "$($MSG publish $T commit 0 $W/entry.json)" "seal before its window (refused)"
until [ "$(date +%s)000" -gt $((START + 33000)) ]; do sleep 2; done
send "$($MSG publish $T commit 0 $W/entry.json)" "seal in its window"
send "$($MSG publish $T reveal 0 $W/entry.json)" "reveal too early (refused)"
until [ "$(date +%s)000" -gt $((START + 123000)) ]; do sleep 2; done
send "$($MSG publish $T reveal 0 $W/entry.json)" "reveal in its window"
send "$($MSG publish $T commit 0 $W/entry.json)" "seal after its window (refused)"
