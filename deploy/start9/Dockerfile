ARG BLVM_UI_TAG=0.2.9
FROM ghcr.io/btcdecoded/blvm-ui:${BLVM_UI_TAG}

USER root
RUN apt-get update \
    && apt-get install -y --no-install-recommends tini ca-certificates \
    && apt-get clean \
    && rm -f /var/lib/apt/lists/*_* 2>/dev/null || true

COPY docker_entrypoint.sh /usr/local/bin/docker_entrypoint.sh
RUN chmod 755 /usr/local/bin/docker_entrypoint.sh

EXPOSE 3849 8333

ENTRYPOINT ["/usr/local/bin/docker_entrypoint.sh"]
