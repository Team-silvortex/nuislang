# Each Metal recovery owns its clocks. Compare content only after both
# runtime consumers have validated their own pairs and continuous replay.
check_replay_receipts() {
    awk '
        function digest(s) { return length(s) == 18 && s ~ /^0x[0-9a-f]+$/ }
        # Avoid rounding adjacent 64-bit ticks to the same awk number.
        function earlier(a, b) {
            return length(a) == length(b) ? ("t" a < "t" b) : length(a) < length(b)
        }
        function histories_match(tag) {
            return history[tag, "undo"] == undo[tag] && history[tag, "reflip"] == undo[tag]
        }
        function documents_match(tag) {
            return prefix[tag, "undo"] == undo[tag] && prefix[tag, "reflip"] == undo[tag] &&
                   replaced[tag, "undo"] == replaced[tag, "reflip"] &&
                   refused[tag, "undo"] == clean[tag, "undo"] &&
                   refused[tag, "reflip"] == clean[tag, "reflip"] &&
                   earlier(clean_end[tag], refused_start[tag, "undo"]) &&
                   earlier(refused_end[tag, "undo"], refused_start[tag, "reflip"]) &&
                   !index(mirror[tag], original_side[tag]) && !index(mirror[tag], mirror_side[tag])
        }
        function third_matches(tag) {
            return third_base[tag, "undo"] == base[tag] && third_base[tag, "reflip"] == base[tag] &&
                   third_first[tag, "undo"] == third_first[tag, "reflip"] &&
                   earlier(refused_end[tag, "reflip"], third_start[tag, "undo"]) &&
                   earlier(third_end[tag, "undo"], third_start[tag, "reflip"]) &&
                   !index(mirror[tag] " " result[tag], third_upright[tag]) &&
                   !index(mirror[tag] " " result[tag], third_mirrored[tag])
        }
        $1 == "third-delivery" {
            # Seven presentations, uploads for draws 4..6, seven fences, refusal event and assignment.
            if (NF != 22 || $2 !~ /^(stage0|candidate)-[0-9]+x[0-9]+$/ || $3 !~ /^(undo|reflip)$/ ||
                    $21 !~ /^9$/ || $22 !~ /^5$/) bad = 1
            split($2, parts, "-")
            if (++documents[parts[1], $3, $1] != 1) bad = 1
            for (i = 4; i <= 13; i++) if (!digest($i)) bad = 1
            for (i = 14; i <= 20; i++) {
                if ($i !~ /^[1-9][0-9]*$/ || (i > 14 && !earlier($(i-1), $i))) bad = 1
            }
            third_base[$2, $3] = $4 " " $5 " " $6 " " $7 " " $8 " " $11
            third_first[$2, $3] = $9 " " $12
            third_start[$2, $3] = $14
            third_end[$2, $3] = $20
            if ($3 == "undo") {
                if ($9 != $10 || $12 != $13) bad = 1
            } else {
                if ($12 == $13) bad = 1
                third_upright[$2] = $12
                third_mirrored[$2] = $13
                third_result[$2] = $9 " " $10 " " $12 " " $13
            }
            next
        }
        $1 == "document-delivery" || $1 == "refused-delivery" {
            # Six presentations, two post-replacement uploads, six independent fences.
            refusal = ($1 == "refused-delivery")
            if (NF != (refusal ? 19 : 17) || $2 !~ /^(stage0|candidate)-[0-9]+x[0-9]+$/ ||
                    $3 !~ /^(undo|reflip)$/) bad = 1
            split($2, parts, "-")
            if (++documents[parts[1], $3, $1] != 1 || $7 != $5) bad = 1
            for (i = 4; i <= 11; i++) if (!digest($i)) bad = 1
            for (i = 12; i <= 17; i++) {
                if ($i !~ /^[1-9][0-9]*$/ || (i > 12 && !earlier($(i-1), $i))) bad = 1
            }
            projection = $4 " " $5 " " $6 " " $7 " " $8 " " $9 " " $10 " " $11
            if (refusal) {
                # Input 9 must not advance the five already installed assignments.
                if ($18 !~ /^9$/ || $19 !~ /^5$/) bad = 1
                refused[$2, $3] = projection
                refused_start[$2, $3] = $12
                refused_end[$2, $3] = $17
                next
            }
            clean[$2, $3] = projection
            if ($3 == "reflip") clean_end[$2] = $17
            prefix[$2, $3] = parts[2] " " $4 " " $5 " " $6
            if (index(prefix[$2, $3], $8) || index(prefix[$2, $3], $9)) bad = 1
            replaced[$2, $3] = $8 " " $10
            if ($3 == "undo") {
                if ($8 != $9 || $10 != $11) bad = 1
                base[$2] = $4 " " $5 " " $6 " " $7 " " $8 " " $10
            } else {
                if ($8 == $9 || $10 == $11) bad = 1
                original_side[$2] = $10
                mirror_side[$2] = $11
                result[$2] = $8 " " $9 " " $10 " " $11
            }
            next
        }
        $1 == "history-delivery" {
            # lane, edit before draw 3, five image digests, five physical ticks.
            if (NF != 13 || $2 !~ /^(stage0|candidate)-[0-9]+x[0-9]+$/ || $3 !~ /^(undo|reflip)$/) bad = 1
            split($2, parts, "-")
            if (++histories[parts[1], $3] != 1 || $7 != $5 || $8 != ($3 == "undo" ? $5 : $6)) bad = 1
            for (i = 4; i <= 8; i++) if (!digest($i)) bad = 1
            for (i = 9; i <= 13; i++) {
                if ($i !~ /^[1-9][0-9]*$/ || (i > 9 && !earlier($(i-1), $i))) bad = 1
            }
            history[$2, $3] = parts[2] " " $4 " " $5 " " $6
            next
        }
        $1 == "replay-delivery" || $1 == "mirror-delivery" || $1 == "sequence-delivery" || $1 == "undo-delivery" {
            if (!digest($3) || !digest($4) || $3 == $4) bad = 1
            if ($2 !~ /^(stage0|candidate)-[0-9]+x[0-9]+$/) bad = 1
            split($2, parts, "-")
            if ($1 == "undo-delivery") {
                if (NF != 10 || !digest($5) || $6 != $4 || ++undos[parts[1]] != 1) bad = 1
                for (i = 7; i <= 10; i++) if ($i !~ /^[1-9][0-9]*$/) bad = 1
                if (!earlier($7, $8) || !earlier($8, $9) || !earlier($9, $10)) bad = 1
                undo[$2] = parts[2] " " $3 " " $4 " " $5
                next
            }
            if ($1 == "sequence-delivery") {
                if (NF != 8 || !digest($5) || ++runs[parts[1]] != 1) bad = 1
                for (i = 6; i <= 8; i++) if ($i !~ /^[1-9][0-9]*$/) bad = 1
                if (!earlier($6, $7) || !earlier($7, $8)) bad = 1
                sequence[$2] = parts[2] " " $3 " " $4 " " $5
                next
            }
            if ($1 == "mirror-delivery") {
                if (NF != 5 || !digest($5)) bad = 1
                if (++controls[parts[1]] > 1) bad = 1
                mirror[$2] = $3 " " $4 " " $5
                flipped[$2] = $5
                next
            }
            if (NF != 4) bad = 1
            seen[parts[1]]++
            lane[parts[1]] = $2
            pair[parts[1]] = parts[2] " " $3 " " $4
        }
        END {
            seed = lane["stage0"]
            candidate = lane["candidate"]
            if (bad || seen["stage0"] != 1 || seen["candidate"] != 1 ||
                    pair["stage0"] != pair["candidate"] ||
                    !(seed in mirror) || !(candidate in mirror) ||
                    mirror[seed] != mirror[candidate] ||
                    sequence[seed] != (pair["stage0"] " " flipped[seed]) ||
                    sequence[candidate] != sequence[seed] ||
                    undo[seed] != sequence[seed] || undo[candidate] != sequence[candidate] ||
                    !histories_match(seed) || !histories_match(candidate) ||
                    !documents_match(seed) || !documents_match(candidate) ||
                    !third_matches(seed) || !third_matches(candidate) ||
                    result[seed] != result[candidate] || third_result[seed] != third_result[candidate] ||
                    index(pair["stage0"], flipped[seed])) exit 1
            print pair["stage0"], mirror[seed], result[seed], third_result[seed]
        }
    ' "$1" >"$2" || {
        echo "missing, repeated or mismatched recovered replay deliveries" >&2
        return 1
    }
}

check_recovered_replay() {
    local seed=$1 candidate=$2 dir=$3
    NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_GROW_PROVIDER_STREAM=1 \
        bash "$root/scripts/check-token-hex-bootstrap.sh" "$seed" "$candidate" --showcase-reload-slots-live \
        | tee "$dir/recovered.log"
    check_replay_receipts "$dir/recovered.log" "$dir/recovered.pair"
}
