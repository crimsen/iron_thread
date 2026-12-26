// swift-tools-version:5.3
import PackageDescription

let package = Package(
  name: "tauri-plugin-orientation",
  platforms: [
    .macOS(.v10_13),
    .iOS(.v13),
  ],
  products: [
    .library(
      name: "tauri-plugin-orientation",
      type: .static,
      targets: ["tauri-plugin-orientation"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-orientation",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
