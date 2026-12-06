# Image MOC du runner (cdc §4.6) : bash seul, aucun réseau au build.
FROM debian:bookworm-slim
COPY runner.sh /usr/local/bin/runner.sh
COPY cao-ecrire-sortie.sh /usr/local/bin/cao-ecrire-sortie
COPY cao-derniere-sortie.sh /usr/local/bin/cao-derniere-sortie
COPY cao-bulle.sh /usr/local/bin/cao-bulle
COPY cao-parametres.sh /usr/local/bin/cao-parametres
RUN chmod +x /usr/local/bin/runner.sh /usr/local/bin/cao-ecrire-sortie /usr/local/bin/cao-derniere-sortie /usr/local/bin/cao-bulle /usr/local/bin/cao-parametres
ENTRYPOINT ["/usr/local/bin/runner.sh"]
