// swift-tools-version:5.3
import PackageDescription

let package = Package(
  name: "tauri-plugin-native-camera",
  platforms: [
    .macOS(.v10_13),
    .iOS(.v13),
  ],
  products: [
    .library(
      name: "tauri-plugin-native-camera",
      type: .static,
      targets: ["tauri-plugin-native-camera"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-native-camera",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
