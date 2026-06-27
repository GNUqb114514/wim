{
  description = "Water IME";

  outputs = { nixpkgs, ... }: {
    devShells.x86_64-linux.default =  let
      pkgs = import nixpkgs {
        system = "x86_64-linux";
      };
      toolchain = pkgs.rustPlatform;
    in
    pkgs.mkShell {
      nativeBuildInputs = with pkgs; [
        (with toolchain; [
          rustc
          rust-analyzer cargo
          rustfmt
        ])
      ];

      buildInputs = with pkgs; [
      ];

      env.RUST_SRC_PATH = "${toolchain.rustLibSrc}";
    };
  };
}
