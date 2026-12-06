#!/bin/bash
# Renvoie la valeur reçue sur un point d'entrée de la bulle courante
# (cdc §4.6) : la valeur écrite par la bulle reliée par le câble, via
# son point de sortie. L'entrée et la sortie sont désignées par leur
# **nom** (unique par bulle, espaces permis — le passer entre
# guillemets).
#   cao-entree "<nom d'entrée>"
set -u
: "${CAO_LIAISONS:?CAO_LIAISONS absente}"
: "${CAO_VALEURS:?CAO_VALEURS absente}"
: "${CAO_BULLE_COURANTE:?CAO_BULLE_COURANTE absente — cao-entree fonctionne dans une bulle}"
[ $# -ge 1 ] || { echo "usage : cao-entree \"<nom>\"" >&2; exit 1; }
nom="$1"
# Les sources reliées à cette bulle par un câble dont l'entrée porte
# ce nom (LIAISON|source|nom source|cible|nom cible).
liaisons=$(awk -v cible="$CAO_BULLE_COURANTE" -v nom="$nom" '
    /^LIAISON\|/ {
        split($0, l, "|")
        if (l[4] == cible && l[5] == nom) print l[2] "|" l[3]
    }
' "$CAO_LIAISONS")
if [ -z "$liaisons" ]; then
    echo "cao-entree : aucune liaison « $nom » vers cette bulle" >&2
    exit 1
fi
# La dernière valeur écrite par l'une des sources, sous son nom.
valeur=""
while IFS='|' read -r source nom_source; do
    derniere=$(awk -v ref="$source" -v nom="$nom_source" -F'|' '
        $1 == ref && $2 == nom { ligne = $0 }
        END { if (ligne != "") print ligne }
    ' "$CAO_VALEURS")
    [ -n "$derniere" ] && valeur="$derniere"
done <<EOF
$liaisons
EOF
if [ -z "$valeur" ]; then
    echo "cao-entree : aucune valeur reçue sur « $nom »" >&2
    exit 1
fi
# ref|nom|valeur -> la valeur (elle garde ses propres séparateurs).
echo "${valeur#*|*|}"
