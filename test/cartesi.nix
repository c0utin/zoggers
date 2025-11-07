{ pkgs ? import <nixpkgs> {} }:
pkgs.buildFHSUserEnv {
  name = "cartesi-fhs";
  targetPkgs = pkgs: with pkgs; [
    bash
    coreutils
    dpkg
    gnutar
    gzip
    tar
    make
    gcc
    qemu_user_static   # provides qemu-aarch64, qemu-riscv64, etc.
    binfmt-support     # optional, helps with binfmt_misc
    ca-certificates
    curl
    unzip
    xz
    python3
  ];
  runScript = "bash";
}

