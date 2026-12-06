#!/bin/bash
# Écrit une sortie pour la bulle courante : numero|ref|texte (cdc §4.6).
set -u
: "${CAO_SORTIES:?CAO_SORTIES absente}"
: "${CAO_BULLE_COURANTE:?CAO_BULLE_COURANTE absente — une sortie est écrite depuis une bulle}"
texte=$(printf '%s' "$*" | tr '\n\r' '  ')
numero=$(wc -l < "$CAO_SORTIES" 2>/dev/null || echo 0)
printf '%s|%s|%s\n' "$((numero + 1))" "$CAO_BULLE_COURANTE" "$texte" >> "$CAO_SORTIES"
