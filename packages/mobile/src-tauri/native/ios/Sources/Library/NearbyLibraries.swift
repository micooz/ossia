import Combine
import Foundation
import Network

struct NearbyLibrary: Identifiable, Equatable {
    let name, url: String
    var id: String { url }

    init?(name: String, port: Int, addresses: [Data]) {
        guard (1...65535).contains(port) else { return nil }
        for data in addresses where data.count >= MemoryLayout<sockaddr_in>.size {
            let address = data.withUnsafeBytes { $0.loadUnaligned(as: sockaddr_in.self) }
            guard address.sin_family == AF_INET else { continue }
            let ip = UInt32(bigEndian: address.sin_addr.s_addr)
            // Use the same private IPv4 address space as source/link.rs.
            guard ip >> 24 == 10 || ip >> 20 == 0xac1 || ip >> 16 == 0xc0a8 else { continue }
            let host = withUnsafeBytes(of: address.sin_addr) { $0.map(String.init).joined(separator: ".") }
            self.name = name
            url = "http://\(host):\(port)"
            return
        }
        return nil
    }

    static func sortedUnique(_ results: some Sequence<NearbyLibrary>) -> [NearbyLibrary] {
        var seen = Set<String>()
        return results.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
            .filter { seen.insert($0.url).inserted }
    }
}

// Resolve Bonjour candidates without opening a connection. The Rust client still
// verifies the library identity and authorization before requesting any scores.
final class NearbyLibraries: NSObject, ObservableObject, NetServiceDelegate {
    @Published private(set) var libraries: [NearbyLibrary] = []
    @Published private(set) var blocked = false
    @Published private(set) var searching = false
    private var browser: NWBrowser?
    private var services: [NWEndpoint: NetService] = [:]
    private var results: [NWEndpoint: NearbyLibrary] = [:]

    func start() {
        guard browser == nil else { return }
        let next = NWBrowser(for: .bonjour(type: "_ossia._tcp", domain: "local."), using: .tcp)
        browser = next
        blocked = false
        searching = true
        next.stateUpdateHandler = { [weak self, weak next] state in
            guard let self, let next, self.browser === next else { return }
            switch state {
            case .waiting(let error), .failed(let error):
                self.blocked = error == .dns(Int32(kDNSServiceErr_PolicyDenied))
                self.searching = false
            case .ready:
                self.blocked = false
            default: break
            }
        }
        next.browseResultsChangedHandler = { [weak self, weak next] entries, _ in
            guard let self, let next, self.browser === next else { return }
            self.update(Set(entries.map(\.endpoint)))
        }
        next.start(queue: .main)
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self, weak next] in
            guard let self, let next, self.browser === next else { return }
            self.searching = false
        }
    }

    func stop() {
        browser?.cancel()
        browser = nil
        update([])
        searching = false
    }

    private func update(_ endpoints: Set<NWEndpoint>) {
        for endpoint in Set(services.keys).subtracting(endpoints) {
            services.removeValue(forKey: endpoint)?.stop()
            results.removeValue(forKey: endpoint)
        }
        publish()
        for endpoint in endpoints where services[endpoint] == nil {
            guard case let .service(name, type, domain, _) = endpoint else { continue }
            let service = NetService(domain: domain, type: type, name: name)
            services[endpoint] = service
            service.delegate = self
            service.resolve(withTimeout: 5)
        }
    }

    func netServiceDidResolveAddress(_ sender: NetService) {
        guard let endpoint = services.first(where: { $0.value === sender })?.key,
              let library = NearbyLibrary(name: sender.name, port: sender.port,
                                          addresses: sender.addresses ?? []) else { return }
        results[endpoint] = library
        publish()
    }

    private func publish() {
        libraries = NearbyLibrary.sortedUnique(results.values)
    }

    deinit { browser?.cancel() }
}
