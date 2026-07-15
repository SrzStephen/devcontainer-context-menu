# Build image for packaging the Windows installer into an Intune .intunewin
# file. The official Microsoft Win32 Content Prep Tool (IntuneWinAppUtil.exe)
# is a .NET Framework executable, so we run it under Wine to build the package
# on Linux instead of a Windows runner. Referenced by the `build-intunewin`
# recipe in the justfile and by the release workflow.
#
# Wine's bundled Mono ships an incomplete System.IO.Packaging, and the tool
# crashes on it (NullReferenceException while zipping the final package), so we
# install the genuine .NET Framework 4.8 via winetricks instead.
FROM debian:bookworm-slim

ARG CONTENT_PREP_TOOL_VERSION=v1.8.7
ARG WINE_MONO_VERSION=7.4.0

ENV WINEDEBUG=-all \
    WINEPREFIX=/opt/wineprefix \
    WINEARCH=win64 \
    DISPLAY=

RUN dpkg --add-architecture i386 \
    && apt-get update -qq \
    && apt-get install -y -qq --no-install-recommends \
        wine wine64 wine32 \
        ca-certificates curl cabextract xvfb xauth \
    && rm -rf /var/lib/apt/lists/*

# winetricks is not packaged in Debian main; fetch the standalone script.
RUN curl -fsSL -o /usr/local/bin/winetricks \
        https://raw.githubusercontent.com/Winetricks/winetricks/master/src/winetricks \
    && chmod +x /usr/local/bin/winetricks

# Bake wine-mono so winetricks' initial wineboot runs offline and never blocks
# on the "download Mono?" prompt. winetricks removes it again for dotnet48.
RUN mkdir -p /usr/share/wine/mono \
    && curl -fsSL -o "/usr/share/wine/mono/wine-mono-${WINE_MONO_VERSION}-x86.msi" \
        "https://dl.winehq.org/wine/wine-mono/${WINE_MONO_VERSION}/wine-mono-${WINE_MONO_VERSION}-x86.msi"

# Pin the official content-prep tool by tag (the exe lives in the repo tree;
# its GitHub releases carry no assets).
RUN curl -fsSL -o /opt/IntuneWinAppUtil.exe \
    "https://github.com/microsoft/Microsoft-Win32-Content-Prep-Tool/raw/${CONTENT_PREP_TOOL_VERSION}/IntuneWinAppUtil.exe"

# Install genuine .NET Framework 4.8 into the baked prefix (the installer needs
# an X server), then drop the now-unused Mono msi to keep the image smaller.
RUN xvfb-run -a winetricks -q dotnet48 \
    && wineserver -w \
    && rm -f /usr/share/wine/mono/*.msi

COPY intunewin-entrypoint.sh /usr/local/bin/build-intunewin
RUN chmod +x /usr/local/bin/build-intunewin

WORKDIR /work
ENTRYPOINT ["build-intunewin"]
