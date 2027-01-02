import SwiftUI

struct EmptyScores: View {
    let state: LibraryState
    let title: String

    var body: some View {
        VStack(spacing: 12) {
            ZStack {
                paper.rotationEffect(.degrees(-14)).offset(x: -12)
                paper.overlay {
                    VStack(spacing: 6) {
                        Image(systemName: "music.quarternote.3").font(.title2)
                        ForEach(0..<3, id: \.self) { _ in
                            Capsule().fill(.secondary.opacity(0.35)).frame(width: 40, height: 2)
                        }
                    }
                }.rotationEffect(.degrees(7))
                Image(systemName: title == "noMatches" ? "magnifyingglass" : "plus.circle.fill")
                    .font(.largeTitle.weight(.semibold)).foregroundStyle(.primary)
                    .frame(width: 54, height: 54)
                    .background(.yellow, in: Circle()).colorScheme(.light)
                    .offset(x: 35, y: 28)
            }
            .accessibilityHidden(true).padding(.bottom, 12)
            Text(state[title]).font(.title3.bold())
            if title == "noMatches" {
                Text(state["changeSearch"]).foregroundStyle(.secondary)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(.vertical, 28)
    }

    private var paper: some View {
        RoundedRectangle(cornerRadius: 8)
            .fill(Color(uiColor: .secondarySystemGroupedBackground))
            .frame(width: 68, height: 92)
            .shadow(color: .black.opacity(0.10), radius: 4, y: 2)
    }
}

struct SelectionCircle: View {
    let selected: Bool

    var body: some View {
        Image(systemName: selected ? "checkmark.circle.fill" : "circle")
            .foregroundStyle(selected ? Color.accentColor : Color.secondary)
            .font(.title2).accessibilityHidden(true)
    }
}

private struct StatusBounds: PreferenceKey {
    static let defaultValue: Anchor<CGRect>? = nil
    static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
        value = nextValue() ?? value
    }
}

struct ScoreTile: View {
    let model: LibraryModel
    let item: LibraryRow
    let time: String
    let grid: Bool
    let selecting: Bool
    let selected: Bool
    let action: () -> Void
    @State private var statusVisible = false

    private var attention: Bool {
        item.issue?.isEmpty == false || item.status == "damaged" || !item.notes.isEmpty
    }

    private var statusText: String {
        var offline = item.offline
        if let counts = item.progress, counts.count == 2, counts[1] > 0 {
            offline += "  \(counts[0]) / \(counts[1])"
        }
        return ([offline] + [item.issue].compactMap { $0 } + item.notes).joined(separator: " · ")
    }

    var body: some View {
        Button(action: action) {
            if grid {
                VStack(alignment: .leading, spacing: 8) {
                    PageThumbnail(model: model, row: item)
                        .overlay(alignment: .topTrailing) {
                            if selecting {
                                SelectionCircle(selected: selected)
                                    .background(.background, in: Circle()).padding(8)
                            }
                        }
                    details
                }.contentShape(Rectangle())
            } else {
                HStack(spacing: 12) {
                    if selecting { SelectionCircle(selected: selected) }
                    PageThumbnail(model: model, row: item).frame(width: 46)
                    details
                    if !selecting && attention {
                        statusIcon.frame(width: 44, height: 44)
                    }
                }.padding(.vertical, 10).contentShape(Rectangle())
            }
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
        // The icon follows the truncated title. Keep its tap target above the row button.
        .overlayPreferenceValue(StatusBounds.self) { anchor in
            if let anchor {
                GeometryReader { proxy in
                    let rect = proxy[anchor]
                    Button { statusVisible = true } label: {
                        Color.clear.frame(width: max(44, rect.width), height: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(model.state["statusDetails"])
                    .accessibilityValue(statusText)
                    .position(x: rect.midX, y: rect.midY)
                }
            }
        }
        .alert(item.title, isPresented: $statusVisible) {
            Button(model.state["closeDetails"], role: .cancel) {}
        } message: {
            Text(statusText)
        }
    }

    private var statusIcon: some View {
        indicators.fixedSize().anchorPreference(key: StatusBounds.self, value: .bounds) { $0 }
    }

    private var indicators: some View {
        HStack(spacing: 5) {
            if !item.notes.isEmpty {
                switch item.markStatus {
                case "failed", "conflict":
                    Image(systemName: "exclamationmark.bubble").foregroundStyle(.orange)
                case "pending":
                    Image(systemName: "arrow.triangle.2.circlepath").foregroundStyle(.secondary)
                default:
                    Image(systemName: "pencil.circle").foregroundStyle(.secondary)
                }
            }
            if item.issue?.isEmpty == false && item.status != "damaged" {
                Image(systemName: "exclamationmark.triangle").foregroundStyle(.orange)
            }
            if !attention || item.status == "damaged" { offlineIcon }
        }
        .font(.system(size: attention ? 16 : 13, weight: .medium))
        .frame(minWidth: 32, minHeight: 22, alignment: .leading)
        .accessibilityHidden(true)
    }

    private var details: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 5) {
                Text(item.title).font(.headline).lineLimit(1)
                if !selecting && (grid || !attention) { statusIcon }
            }
            Text([item.detail, time].filter { !$0.isEmpty }.joined(separator: " · "))
                .font(.caption).foregroundStyle(.secondary).lineLimit(2)
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
    }

    @ViewBuilder private var offlineIcon: some View {
        switch item.status {
        case "preparing":
            if let counts = item.progress, counts.count == 2 {
                if counts[1] > 0 {
                    ZStack {
                        Circle().stroke(.secondary.opacity(0.2), lineWidth: 2)
                        Circle().trim(from: 0, to: min(1, CGFloat(counts[0]) / CGFloat(counts[1])))
                            .stroke(Color.accentColor, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                            .rotationEffect(.degrees(-90))
                    }.frame(width: 16, height: 16)
                } else {
                    ProgressView().controlSize(.small)
                }
            } else {
                Image(systemName: "pause.circle").foregroundStyle(.secondary)
            }
        case "damaged":
            Image(systemName: "exclamationmark.circle").foregroundStyle(.red)
        case "playable":
            HStack(spacing: -6) {
                Image(systemName: "checkmark")
                Image(systemName: "checkmark")
            }.foregroundStyle(.tint)
        default:
            Image(systemName: "checkmark").foregroundStyle(.secondary)
        }
    }
}
