import Foundation
import Testing
@testable import tauri_plugin_ossia_native

struct NearbyLibrariesTests {
    private func address(_ host: String) -> Data {
        var value = sockaddr_in()
        value.sin_family = sa_family_t(AF_INET)
        value.sin_addr.s_addr = inet_addr(host)
        return withUnsafeBytes(of: value) { Data($0) }
    }

    @Test(arguments: ["10.0.0.1", "172.16.0.1", "172.31.255.254", "192.168.1.2"])
    func firstPrivateAddress(_ host: String) {
        let addresses = [Data([1]), Data(count: 16), address("8.8.8.8"), address(host), address("10.0.0.2")]
        let result = NearbyLibrary(name: "Mac", port: 65535, addresses: addresses)
        #expect(result?.url == "http://\(host):65535")
    }

    @Test func invalidEndpoints() {
        for host in ["127.0.0.1", "172.15.255.255", "172.32.0.1", "192.169.0.1", "169.254.0.1"] {
            #expect(NearbyLibrary(name: "Mac", port: 1, addresses: [address(host)]) == nil)
        }
        for port in [-1, 0, 65536] {
            #expect(NearbyLibrary(name: "Mac", port: port, addresses: [address("10.0.0.1")]) == nil)
        }
    }

    @Test func sortBeforeDeduplicatingByURL() throws {
        let addresses = [address("10.0.0.1")]
        let first = try #require(NearbyLibrary(name: "Mac 2", port: 1, addresses: addresses))
        let alias = try #require(NearbyLibrary(name: "Mac 9", port: 1, addresses: addresses))
        let second = try #require(NearbyLibrary(name: "Mac 10", port: 2, addresses: addresses))
        #expect(NearbyLibrary.sortedUnique([alias, second, first]) == [first, second])
        #expect(NearbyLibrary.sortedUnique([second, alias]) == [alias, second])
    }
}
