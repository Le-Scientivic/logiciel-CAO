#!/bin/bash
# Runner MOC (cdc §4.6) : exécute le programme ligne par ligne en
# re-ouvrant le fichier à chaque itération (curseur d'octets) — un
# script peut modifier son propre programme, la suite suit les
# modifications (le buffer de lecture de bash n'est pas fiable).
set -u
: "${CAO_PROGRAMME:?CAO_PROGRAMME absente}"
erreurs="${CAO_ERREURS:-/cao/erreurs.out}"
position=0
while :; do
    reste=$(tail -c +"$((position + 1))" "$CAO_PROGRAMME")
    [ -z "$reste" ] && exit 0
    ligne=${reste%%$'\n'*}
    if [ "$ligne" = "$reste" ]; then
        # Dernière ligne sans retour à la ligne final.
        avance=$(printf '%s' "$ligne" | wc -c)
        fin=1
    else
        avance=$(printf '%s\n' "$ligne" | wc -c)
        fin=0
    fi
    position=$((position + avance))
    case "$ligne" in
        '#CAO bulle '*)
            # #CAO bulle <ref> <nom...> : change la bulle courante.
            courante="${ligne#'#CAO bulle '}"
            export CAO_BULLE_COURANTE="${courante%% *}"
            ;;
        '') ;;
        *)
            eval "$ligne"
            code=$?
            if [ "$code" -ne 0 ]; then
                printf '%s|%s|%s\n' "${CAO_BULLE_COURANTE:-}" "$code" "$ligne" >> "$erreurs"
            fi
            ;;
    esac
    [ "$fin" -eq 1 ] && exit 0
done
