{pkgs}: let
  zellijNavRoot = ./nav;
  zellijNavSwitcherRoot = ./nav/wasm/switcher;
  cleanZellijSource = src: excludePrefixes:
    pkgs.lib.cleanSourceWith {
      inherit src;
      filter = path: _type: let
        rel = pkgs.lib.removePrefix "${toString src}/" (toString path);
      in
        !(builtins.any (prefix: pkgs.lib.hasPrefix prefix rel) excludePrefixes);
    };
  /*
  * Darwin의 일반 openssl 속성은 부트스트랩 패키지를 가리킬 수 있다.
  * WASM에는 기존 빌드와 같은 최종 stdenv의 OpenSSL을 연결한다.
  */
  wasmOpenSSL = pkgs.openssl_3_5;
  zellijWasmToolchain = pkgs.rust-bin.stable.latest.default.override {
    targets = ["wasm32-wasip1"];
  };
  zellijWasmRustPlatform = pkgs.makeRustPlatform {
    cargo = zellijWasmToolchain;
    rustc = zellijWasmToolchain;
  };
  stockUnwrapped = assert pkgs.lib.assertMsg (pkgs.zellij-unwrapped.version == "0.46.0")
  "Zellij patches target 0.46.0. Refresh and verify the patches before upgrading.";
    pkgs.zellij-unwrapped;
  zellijBuiltinPlugin = name: patch:
    zellijWasmRustPlatform.buildRustPackage {
      pname = "zellij-${name}";
      inherit (stockUnwrapped) version src cargoDeps;
      patches = [patch];
      nativeBuildInputs = [pkgs.pkg-config];
      buildInputs = [wasmOpenSSL];
      OPENSSL_INCLUDE_DIR = "${wasmOpenSSL.dev}/include";
      OPENSSL_LIB_DIR = "${wasmOpenSSL.out}/lib";
      doCheck = false;
      buildPhase = ''
        runHook preBuild
        cargo build --offline --locked --release --target wasm32-wasip1 --package ${name}
        runHook postBuild
      '';
      installPhase = ''
        runHook preInstall
        install -Dm644 target/wasm32-wasip1/release/${name}.wasm "$out/share/zellij/plugins/${name}.wasm"
        runHook postInstall
      '';
    };
  zellijSessionManager = zellijBuiltinPlugin "session-manager" ./patches/zellij-session-manager.patch;
  zellijBars = zellijBuiltinPlugin "bars" ./patches/zellij-bars.patch;
  managedUnwrapped = stockUnwrapped.overrideAttrs (old: {
    patches =
      (old.patches or [])
      ++ [
        ./patches/zellij-wezterm-client.patch
        ./patches/zellij-picker-query.patch
        ./patches/zellij-root-attention.patch
      ];
    /*
    * 숨긴 bar와 세션 관리는 내장 플러그인 ID와 권한을 사용한다.
    * Zellij가 컴파일에 포함하는 위치에 수정된 WASM을 배치한다.
    */
    postPatch =
      old.postPatch
      + ''
        cp ${zellijSessionManager}/share/zellij/plugins/session-manager.wasm zellij-utils/assets/plugins/session-manager.wasm
        cp ${zellijBars}/share/zellij/plugins/bars.wasm zellij-utils/assets/plugins/bars.wasm
      '';
  });
in {
  zellij = pkgs.zellij.override {zellij-unwrapped = managedUnwrapped;};

  nav = pkgs.rustPlatform.buildRustPackage {
    pname = "zellij-nav";
    version = "0.1.0";
    src = cleanZellijSource zellijNavRoot ["target/" "wasm/"];
    cargoLock.lockFile = ./nav/Cargo.lock;
  };

  navPlugins = zellijWasmRustPlatform.buildRustPackage {
    pname = "zellij-nav-switcher";
    version = "0.1.0";
    src = cleanZellijSource zellijNavSwitcherRoot ["target/"];
    cargoLock.lockFile = ./nav/wasm/switcher/Cargo.lock;
    nativeBuildInputs = [pkgs.pkg-config];
    buildInputs = [wasmOpenSSL];
    OPENSSL_INCLUDE_DIR = "${wasmOpenSSL.dev}/include";
    OPENSSL_LIB_DIR = "${wasmOpenSSL.out}/lib";
    doCheck = false;
    buildPhase = ''
      runHook preBuild
      cargo build --offline --release --target wasm32-wasip1
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      install -Dm644 target/wasm32-wasip1/release/zellij-nav-switcher.wasm "$out/share/zellij/plugins/zellij-nav-switcher.wasm"
      install -Dm644 target/wasm32-wasip1/release/zellij-nav-notifier.wasm "$out/share/zellij/plugins/zellij-nav-notifier.wasm"
      runHook postInstall
    '';
  };

  zestty = pkgs.stdenvNoCC.mkDerivation {
    pname = "zestty";
    version = "0.2.1";
    src = pkgs.fetchurl {
      url = "https://github.com/aidantlynch00/zestty/releases/download/v0.2.1/zestty";
      hash = "sha256-vGQ8vvzMX9TnTect7P5s2r5iAQqHk+Mqd40Sy3ady7o=";
    };
    dontUnpack = true;
    installPhase = ''
      install -Dm755 "$src" "$out/bin/zestty"
    '';
  };

  roomWasm = pkgs.fetchurl {
    url = "https://github.com/rvcas/room/releases/download/v1.2.1/room.wasm";
    hash = "sha256-kLSDpAt2JGj7dYYhYFh6BfvtzVwTrcs+0jHwG/nActE=";
  };

  forgotWasm = pkgs.fetchurl {
    url = "https://github.com/karimould/zellij-forgot/releases/download/0.4.2/zellij_forgot.wasm";
    hash = "sha256-MRlBRVGdvcEoaFtFb5cDdDePoZ/J2nQvvkoyG6zkSds=";
  };

  zesttyWasm = pkgs.fetchurl {
    url = "https://github.com/aidantlynch00/zestty/releases/download/v0.2.1/zestty.wasm";
    hash = "sha256-AOBm2BUOuGtw6LwvD1acUEFqiKevKaqZ4vJ015yVOf8=";
  };
}
