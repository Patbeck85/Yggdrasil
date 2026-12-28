#!/usr/bin/env bash
# scripts/check_layering.sh
#
# Prüft, dass in den Item-Dateien keine direkten sqlx::query-/query_as-Aufrufe
# vorkommen. Die Item-Regeln sollen ueber Repository-Methoden in rathena-db
# laufen (Schicht-Regel, Schritt 2 des rathena-game Piloten).
#
# Dieses Skript prüft nur die Item-Dateien. Die Ausweitung auf andere Bereiche
# ist nicht Teil dieses Auftrags.
set -euo pipefail

ITEM_FILES=(
    "crates/rathena-map/src/handlers/items.rs"
    "crates/rathena-map/src/item_ops.rs"
)

FOUND=0
for file in "${ITEM_FILES[@]}"; do
    if [ -f "$file" ]; then
        # Suche nach tatsächlichen Aufrufen (sqlx::query( oder sqlx::query_as( ),
        # schließe reine Kommentarzeilen aus.
        if grep -nE 'sqlx::(query|query_as)\s*\(' "$file" | grep -v '^\s*//' >/dev/null 2>&1; then
            echo "FEHLER: $file enthaelt direkte sqlx::query/sqlx::query_as-Aufrufe (soll ueber Repository in rathena-db laufen):"
            grep -nE 'sqlx::(query|query_as)\s*\(' "$file" | grep -v '^\s*//'
            FOUND=1
        fi
    fi
done

if [ "$FOUND" -ne 0 ]; then
    exit 1
fi

echo "OK: Keine direkten sqlx::query/sqlx::query_as-Aufrufe in Item-Dateien."
exit 0
