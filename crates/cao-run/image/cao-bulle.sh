#!/bin/bash
# Renvoie la référence d'une bulle du plateau courant (cdc §4.6) :
# moi (défaut), precedente ou prochaine — dans l'ordre du programme.
set -u
: "${CAO_BULLES:?CAO_BULLES absente}"
cible="${1:-moi}"
courante="${CAO_BULLE_COURANTE:?CAO_BULLE_COURANTE absente — cao-bulle fonctionne dans une bulle}"
refs=$(awk '/^BULLE / { print $2 }' "$CAO_BULLES")
position=$(printf '%s\n' "$refs" | grep -n -x -F "$courante" | head -n 1 | cut -d: -f1)
if [ -z "$position" ]; then
    echo "cao-bulle : bulle courante introuvable : $courante" >&2
    exit 1
fi
case "$cible" in
    moi) ref="$courante" ;;
    precedente) ref=$(printf '%s\n' "$refs" | sed -n "$((position - 1))p") ;;
    prochaine) ref=$(printf '%s\n' "$refs" | sed -n "$((position + 1))p") ;;
    *)
        echo "usage : cao-bulle [moi|precedente|prochaine]" >&2
        exit 1
        ;;
esac
if [ -z "$ref" ]; then
    echo "cao-bulle : pas de bulle $cible (bord de liste)" >&2
    exit 1
fi
echo "$ref"
