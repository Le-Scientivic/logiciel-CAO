#!/bin/bash
# Écrit une sortie pour la bulle courante (cdc §4.6).
#   cao-ecrire-sortie "info"
#       l'info s'affiche sous la bulle lors du Run ;
#   cao-ecrire-sortie "valeur" "<nom de sortie>"
#       l'info s'affiche ET la valeur est transmise par le point de
#       sortie nommé (une entrée du même nom la récupère par câble,
#       via cao-entree). Le nom peut contenir des espaces — le passer
#       entre guillemets.
set -u
: "${CAO_SORTIES:?CAO_SORTIES absente}"
: "${CAO_BULLE_COURANTE:?CAO_BULLE_COURANTE absente — une sortie est écrite depuis une bulle}"
[ $# -ge 1 ] || { echo "usage : cao-ecrire-sortie \"info\" [\"<sortie>\"]" >&2; exit 1; }
texte="$1"
if [ $# -ge 2 ]; then
    nom="$2"
    : "${CAO_VALEURS:?CAO_VALEURS absente}"
    # Le point de sortie nommé doit exister sur la bulle (POINT|sens|nom|type).
    if ! awk -v ref="$CAO_BULLE_COURANTE" -v nom="$nom" '
        /^BULLE / { split($0, m, " "); dans = (m[2] == ref) }
        dans && /^POINT\|/ {
            split($0, p, "|")
            if (p[2] == "sortie" && p[3] == nom) trouve = 1
        }
        END { exit !trouve }
    ' "${CAO_BULLES:?CAO_BULLES absente}"; then
        echo "cao-ecrire-sortie : la bulle n'a pas de sortie « $nom »" >&2
        exit 1
    fi
    printf '%s|%s|%s\n' "$CAO_BULLE_COURANTE" "$nom" "$texte" >> "$CAO_VALEURS"
fi
texte=$(printf '%s' "$texte" | tr '\n\r' '  ')
numero=$(wc -l < "$CAO_SORTIES" 2>/dev/null || echo 0)
printf '%s|%s|%s\n' "$((numero + 1))" "$CAO_BULLE_COURANTE" "$texte" >> "$CAO_SORTIES"
