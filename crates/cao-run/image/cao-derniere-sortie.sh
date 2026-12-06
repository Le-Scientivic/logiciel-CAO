#!/bin/bash
# Renvoie le texte de la dernière sortie écrite (cdc §4.6) — la sortie
# d'une bulle devient l'entrée de la suivante.
set -u
: "${CAO_SORTIES:?CAO_SORTIES absente}"
[ -s "$CAO_SORTIES" ] || exit 1
tail -n 1 "$CAO_SORTIES" | cut -d'|' -f3-
