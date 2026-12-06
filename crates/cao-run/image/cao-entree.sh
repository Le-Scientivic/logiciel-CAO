#!/bin/bash
# Renvoie la valeur reçue sur un point d'entrée de la bulle courante
# (cdc §4.6) : la valeur écrite par la bulle reliée par le câble, via
# son point de sortie de même nom.
#   cao-entree <nom>
set -u
: "${CAO_LIAISONS:?CAO_LIAISONS absente}"
: "${CAO_VALEURS:?CAO_VALEURS absente}"
: "${CAO_BULLE_COURANTE:?CAO_BULLE_COURANTE absente — cao-entree fonctionne dans une bulle}"
[ $# -ge 1 ] || { echo "usage : cao-entree <nom>" >&2; exit 1; }
nom="$1"
# Les bulles sources reliées à cette bulle par un câble de ce nom.
sources=$(awk -v cible="$CAO_BULLE_COURANTE" -v nom="$nom" '
    /^LIAISON / && $3 == nom && $4 == cible { print $2 }
' "$CAO_LIAISONS")
if [ -z "$sources" ]; then
    echo "cao-entree : aucune liaison « $nom » vers cette bulle" >&2
    exit 1
fi
# La dernière valeur écrite par l'une des sources.
valeur=""
while IFS= read -r source; do
    derniere=$(awk -v ref="$source" -v nom="$nom" -F'|' '
        $1 == ref && $2 == nom { ligne = $0 }
        END { if (ligne != "") print ligne }
    ' "$CAO_VALEURS")
    [ -n "$derniere" ] && valeur="$derniere"
done <<EOF
$sources
EOF
if [ -z "$valeur" ]; then
    echo "cao-entree : aucune valeur reçue sur « $nom »" >&2
    exit 1
fi
# ref|nom|valeur -> la valeur (elle garde ses propres séparateurs).
echo "${valeur#*|*|}"
