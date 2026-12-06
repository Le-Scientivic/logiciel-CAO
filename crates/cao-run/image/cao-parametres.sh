#!/bin/bash
# Renvoie les paramètres (champs) d'une bulle : une ligne nom=valeur
# par paramètre (cdc §4.6). Défaut : la bulle courante. Combiné à
# cao-bulle : cao-parametres $(cao-bulle precedente).
set -u
: "${CAO_BULLES:?CAO_BULLES absente}"
ref="${1:-${CAO_BULLE_COURANTE:?précisez une référence, ou appelez depuis une bulle}}"
awk -v visee="$ref" '
    /^BULLE / { dans = ($2 == visee) }
    dans && /^CHAMP / { sub(/^CHAMP /, ""); print }
' "$CAO_BULLES"
