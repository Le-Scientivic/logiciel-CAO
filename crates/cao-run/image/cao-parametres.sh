#!/bin/bash
# Renvoie les paramètres (champs) d'une bulle (cdc §4.6) :
#   cao-parametres                 : tous ceux de la bulle courante (nom=valeur)
#   cao-parametres <ref>           : tous ceux d'une autre bulle
#   cao-parametres "<nom>"         : la valeur de ce paramètre (bulle courante)
#   cao-parametres "<nom>" <ref>   : la valeur de ce paramètre, dans une autre bulle
# Un argument qui référence une bulle existante est une référence ;
# sinon c'est un nom de paramètre (guillemets recommandés : les noms
# libres peuvent contenir des espaces).
set -u
: "${CAO_BULLES:?CAO_BULLES absente}"
premier="${1:-}"
second="${2:-}"

# Tous les paramètres d'une bulle, une ligne nom=valeur.
lister() {
    awk -v visee="$1" '
        /^BULLE / { dans = ($2 == visee) }
        dans && /^CHAMP / { sub(/^CHAMP /, ""); print }
    ' "$CAO_BULLES"
}

# Sans argument : la bulle courante.
if [ -z "$premier" ]; then
    lister "${CAO_BULLE_COURANTE:?précisez une référence, ou appelez depuis une bulle}"
    exit 0
fi

# Un argument qui désigne une bulle : la forme par référence.
if [ -z "$second" ] && awk -v visee="$premier" '
        $1 == "BULLE" && $2 == visee { trouve = 1; exit }
        END { exit !trouve }
    ' "$CAO_BULLES"; then
    lister "$premier"
    exit 0
fi

# Sinon : la valeur du paramètre nommé, dans la bulle visée.
nom="$premier"
ref="${second:-${CAO_BULLE_COURANTE:?précisez une référence, ou appelez depuis une bulle}}"
if awk -v visee="$ref" -v nom="$nom" '
        /^BULLE / { dans = ($2 == visee) }
        dans && index($0, "CHAMP " nom "=") == 1 {
            print substr($0, length("CHAMP " nom "=") + 1)
            trouve = 1
            exit
        }
        END { exit !trouve }
    ' "$CAO_BULLES"; then
    exit 0
fi
echo "cao-parametres : paramètre inconnu : $nom" >&2
exit 1
