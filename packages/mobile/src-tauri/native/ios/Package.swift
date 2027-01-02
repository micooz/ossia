// swift-tools-version:5.7
import PackageDescription

let name = "tauri-plugin-ossia-native"
let package = Package(
    name: name,
    platforms: [.iOS(.v16)],
    products: [.library(name: name, type: .static, targets: [name])],
    dependencies: [.package(name: "Tauri", path: "../.tauri/tauri-api")],
    targets: [
        .target(name: name, dependencies: ["Tauri"], path: "Sources"),
        .testTarget(name: "OssiaNativeTests", dependencies: [.target(name: name), "Tauri"], path: "Tests"),
    ]
)
