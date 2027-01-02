import Foundation

struct NoticeCatalog: Decodable, Sendable {
    let software: [String: String]
    let audio: [String: String]

    static func matches(_ texts: [String: String], query: String) -> [String] {
        texts.keys.filter { query.isEmpty || $0.localizedStandardContains(query) }.sorted {
            if $0 == "Ossia" || $1 == "Ossia" { return $0 == "Ossia" && $1 != "Ossia" }
            return $0.localizedStandardCompare($1) == .orderedAscending
        }
    }
}

enum LegalDocument: CaseIterable {
    case privacy, terms, information, sharing

    func title(_ zh: Bool) -> String {
        switch self {
        case .privacy: return zh ? "隐私政策" : "Privacy policy"
        case .terms: return zh ? "用户协议" : "Terms of use"
        case .information: return zh ? "个人信息收集清单" : "Personal information collected"
        case .sharing: return zh ? "第三方信息共享清单" : "Sharing with third parties"
        }
    }

    func introduction(_ zh: Bool) -> String {
        switch self {
        case .privacy:
            return zh
                ? "本政策适用于 iPhone 和 iPad 版 Ossia，说明应用在您连接乐谱库、阅读、练习及分享乐谱时如何处理信息，以及您可以如何管理这些信息。"
                : "This policy describes how Ossia for iPhone and iPad handles information when you connect to a library, read, practice or share scores. It also explains how you can manage that information."
        case .terms:
            return zh
                ? "本协议适用于 iPhone 和 iPad 版 Ossia。请在连接他人管理的乐谱库、同步修改或向外分享内容前，了解相应的访问范围与数据处理方式。"
                : "These terms apply to Ossia for iPhone and iPad. Before connecting to a library managed by someone else, syncing changes or sharing content, review who can access your work and how the app handles it."
        case .information:
            return zh
                ? "本清单按功能列明信息的来源、用途和保存方式。应用在此设备处理的信息与发送给乐谱来源的信息分别列示。涉及外部接收方的情形另见《第三方信息共享清单》。"
                : "This inventory explains what each feature uses, where the information comes from and where it is kept. It distinguishes on-device processing from information sent to a score source. See Sharing with third parties for recipients."
        case .sharing:
            return zh
                ? "下列情形可能涉及向此设备以外的设备、应用或服务提供信息。接收方取决于您选择的乐谱来源、分享目标或外部链接。已导入乐谱的自动同步也可能产生网络请求。"
                : "The following activities can send information to other devices, apps or services. Recipients depend on the score source, sharing destination or external link you choose. Automatic sync of imported scores can also send requests."
        }
    }

    func content(_ zh: Bool) -> [(String, String)] {
        switch self {
        case .privacy:
            return zh ? [
                ("一、处理目的与范围", "您无需注册账号即可阅读此设备乐谱。为提供离线阅读和播放，应用会在此设备保存您导入的乐谱、版本及播放资源，并记录阅读位置和练习偏好。已下载的内容可离线使用。各项功能涉及的信息详见《个人信息收集清单》。"),
                ("二、权限与配对", "查找和连接电脑乐谱库需要本地网络权限。扫码需要相机权限，您也可手动输入地址。申请连接时，电脑会收到设备名称和配对请求。请核对两端的六位数字，仅在一致时授权。应用将凭据及受信任的根证书保存在系统钥匙串中。"),
                ("三、自动同步与访问范围", "应用启动、回到前台或打开乐谱时，会尝试向原来源检查更新。与电脑乐谱库同步时，当前乐谱的标注和相应版本的绘画会发送至该电脑。可访问该乐谱的其他授权用户可能看到这些内容。电脑端使用的智能助手也可能读取标注。"),
                ("四、保存与清理", "此设备乐谱保留至您删除副本。电脑端删除历史版本后，应用会在同步时清理相应的此设备版本，仍有待同步修改或未解决冲突的版本会保留。其他乐谱仍在使用的音源会继续保存。删除副本不会撤销配对、删除电脑资料或收回已经分享的文件。"),
                ("五、查阅、更正和删除", "您可以在乐谱库查看已导入内容，在阅读器中更正或删除可编辑的标注与绘画，或在列表中选择整份乐谱并删除此设备副本。确认删除前请核对未同步的修改，此类修改可能无法恢复。电脑端记录请联系该乐谱库的管理人处理。"),
                ("六、撤销授权与联系", "您可以在系统设置中关闭相机或本地网络权限，也可在电脑端撤销设备授权以停止后续访问。撤销授权后，此设备已下载的内容仍可阅读。有关本政策的疑问或权利请求，请通过「设置」中的「反馈问题」联系项目维护者。该页面公开可见，请勿发布身份信息、私人乐谱或配对凭据。")
            ] : [
                ("1. Purposes and scope", "You can read local scores without an account. To support offline reading and playback, the app stores imported scores, versions and playback resources on this device. It also saves reading positions and practice preferences. Downloaded content works offline. See Personal information collected for details by feature."),
                ("2. Permissions and pairing", "Local Network access is required to find and connect to a desktop library. Scanning requires Camera access. You can also enter an address manually. The computer receives your device name and pairing request. Approve only if the six digits match on both screens. The app stores credentials and the trusted root certificate in Keychain."),
                ("3. Automatic sync and access", "At launch, on return to the foreground and when you open a score, the app checks its source for updates. Sync sends current score annotations and version-specific drawings to the connected computer. Other authorized users with access to the score may see them. An AI assistant used on the computer may also read the annotations."),
                ("4. Retention and cleanup", "Local scores remain until you remove them. When a desktop version is deleted, sync removes its local counterpart. Versions with pending changes or unresolved conflicts are retained. Other scores may still use shared sounds. Removing a score leaves pairing records, desktop data and previously shared files in place."),
                ("5. Access, correction and deletion", "Review imported content in Scores. You can correct or delete editable annotations and drawings in the reader, or select whole scores to remove from this device. Check pending changes before confirming removal. Unsynced edits may be irrecoverable. Contact the library administrator about records on the computer."),
                ("6. Revocation and contact", "Disable Camera or Local Network access in system settings, or revoke device access on the computer to prevent future connections. Downloaded content remains readable. For questions or requests about your information, contact the maintainers through Report an issue in Settings. The page is public. Keep personal details, private scores and credentials out of posts.")
            ]
        case .terms:
            return zh ? [
                ("一、功能与使用条件", "Ossia 提供乐谱导入、离线阅读、播放练习、标注、绘画及文件导出功能。电脑端负责乐谱源文件的编辑和编译。导入、同步及首次下载音源需要相应来源可用，并受网络和此设备可用空间限制。"),
                ("二、乐谱库访问权限", "请仅连接您有权使用的乐谱库。首次连接须经电脑端授权，授权范围包括阅读与练习。请妥善保管已授权设备。如设备遗失或不再使用，请及时在电脑端撤销其访问权限。"),
                ("三、作品及内容权利", "乐谱、录音、标注和绘画的权利归相应权利人所有。您应在获得许可或法律允许的范围内导入、复制、导出和分享内容。Ossia 的软件许可不授予第三方作品或录音的使用权。分享前请核对导出范围及其中包含的标注和绘画。"),
                ("四、版本、同步与备份", "有可用草稿时，阅读器默认打开草稿。历史版本仅允许绘画，不能新增标注。网络中断或并发修改可能导致同步延迟或冲突。请在设备间核对同步结果并另行备份重要资料。确认删除整份此设备乐谱会一并移除其各版本及未同步的修改。"),
                ("五、开源许可与保障", "Ossia 按 GNU 通用公共许可证第 3 版或后续版本发布。软件的使用、修改、再分发及有关担保和责任的条款详见「开源软件许可」。第三方组件及音源分别适用其许可。本协议不限制开源许可已授予的权利，也不排除适用法律规定不得排除的责任。"),
                ("六、个人信息与反馈", "信息处理方式和权限管理详见《隐私政策》及相关清单。访问外部网站或使用其他应用时，请查阅其适用条款。如对本协议有疑问，请通过「设置」中的「反馈问题」联系项目维护者。")
            ] : [
                ("1. Features and requirements", "Ossia supports score imports, offline reading, playback and practice, annotations, drawing and file export. The computer edits and compiles score source files. Imports, sync and initial sound downloads depend on source availability, connectivity and free space on the device."),
                ("2. Library access", "Connect only to libraries you have permission to use. The computer must approve the first connection for reading and practice. Secure your authorized devices. Revoke access on the computer promptly if a device is lost or no longer in use."),
                ("3. Rights in content", "Rights in scores, recordings, annotations and drawings remain with their respective owners. Import, copy, export and share content only as permitted by license or law. The Ossia software license grants no rights to third-party works or recordings. Check the export range, annotations and drawings before sharing."),
                ("4. Versions, sync and backup", "The reader opens the draft by default when available. You can draw on historical versions but cannot add annotations to them. Interruptions and simultaneous changes may delay sync or cause conflicts. Check results on each device and keep separate backups. Confirming local removal deletes all local versions and unsynced changes for that score."),
                ("5. Licensing and protections", "Ossia is distributed under the GNU General Public License, version 3 or later. See Open source licenses for terms on use, modification, redistribution, warranties and liability. Third-party components and sounds have their own licenses. These terms preserve rights granted under open source licenses and any liability that applicable law prohibits excluding."),
                ("6. Privacy and feedback", "See the Privacy policy and accompanying inventories for information handling and permission controls. Review the applicable terms when visiting external sites or using other apps. Contact the maintainers through Report an issue in Settings with questions about these terms.")
            ]
        case .information:
            return zh ? [
                ("一、附近乐谱库与地址", "进入连接页面时，应用通过本地网络的 Bonjour 服务查找乐谱库名称、局域网地址和端口，用于展示可连接的电脑。您也可输入地址。连接后，此设备保存乐谱库名称、标识和地址，以区分来源并重新连接。"),
                ("二、二维码识别", "仅在您启动扫码并允许相机访问时，应用使用相机画面在此设备识别二维码。应用不保存或上传取景画面。识别出的地址用于查找乐谱库或乐谱。拒绝相机权限后仍可手动输入地址。"),
                ("三、设备配对与验证", "申请授权时，所选电脑会收到系统提供的设备名称、连接地址和随机配对标识。电脑保存已授权设备记录和最近访问时间，用于识别、管理及撤销访问。此设备通过系统钥匙串保存连接凭据和根证书，用于验证后续连接。"),
                ("四、乐谱与练习记录", "导入时，应用从您选择的来源获取并在此设备保存乐谱标题、标识、版本、谱面及播放资源。导入和修改时间用于排序。阅读位置、布局、速度及音色偏好用于在此设备恢复阅读与练习状态。"),
                ("五、标注与绘画", "应用在此设备保存您输入的标注文字、所选谱面位置、笔迹、版本及同步标识，用于还原修改、重试同步和处理冲突。电脑乐谱库中的修改会同步至对应电脑。公开乐谱的标注和绘画仅保存在此设备，除非您主动导出分享。"),
                ("六、文件导出", "导出时，应用根据您选择的页码、格式、文件名及标注和绘画选项在此设备生成临时文件。系统分享操作结束后，应用清理临时文件。您另行保存或发送的副本由相应位置或接收方管理。")
            ] : [
                ("1. Discovery and addresses", "On the connection screen, Bonjour finds library names, local addresses and ports to list nearby computers. You can also enter an address. After connecting, the app stores the library name, identifier and address locally to distinguish sources and reconnect."),
                ("2. QR recognition", "When you start scanning and allow Camera access, the app processes frames on the device to recognize a QR code. It does not save or upload camera frames. The decoded address locates a library or score. You can enter an address if you decline Camera access."),
                ("3. Pairing and verification", "The selected computer receives the device name supplied by the system, connection address and a random pairing identifier. It stores authorized device records and the last access time to identify, manage and revoke access. The app stores credentials and the root certificate in Keychain to verify future connections."),
                ("4. Scores and practice preferences", "The app downloads and stores titles, identifiers, versions, pages and playback resources from the selected source. Import and modification times support sorting. Reading position, layout, tempo and sound preferences restore your reading and practice settings on this device."),
                ("5. Annotations and drawings", "The app stores annotation text, selected locations, strokes, revisions and sync identifiers locally to restore edits, retry sync and handle conflicts. Edits to desktop library scores sync to the corresponding computer. Marks on public scores stay on this device unless you export and share them."),
                ("6. File export", "The app creates temporary local files using your selected pages, format, file name and options for annotations and drawings. It clears temporary files after system sharing ends. The destination or recipient manages any copies you save or send.")
            ]
        case .sharing:
            return zh ? [
                ("一、您连接的电脑乐谱库", "为核验设备和同步乐谱，应用向您选择的电脑发送设备名称、配对请求、乐谱和版本标识、资源请求及需要同步的标注和绘画。电脑可见连接地址。首次授权后，应用会自动检查已导入乐谱的更新。您可以在电脑端撤销授权。"),
                ("二、电脑端的其他使用者和智能助手", "能够访问同一乐谱的授权使用者可能查看同步后的标注和绘画。电脑端启用的智能助手可以读取标注作为提示内容。助手是否向外部服务发送这些内容，取决于电脑端所用工具及其配置。请在写入敏感内容前向乐谱库管理人确认。"),
                ("三、Ossia 官网与公开资源服务", "访问 ossia.apporz.com，或导入、更新公开乐谱及下载所需音源时，提供内容的服务器会收到 IP 地址和请求路径，以返回对应页面或文件。公开乐谱的更新请求不包含您的标注文字或绘画笔迹。"),
                ("四、GitHub 反馈服务", "选择「反馈问题」后，浏览器会访问 GitHub，并向其发送访问所需的网络信息。您提交的问题、账号信息和附件可能公开显示。请在提交前删除隐私信息、私人乐谱和授权凭据。GitHub 对相关信息的处理适用其隐私声明。"),
                ("五、您选择的分享目标", "通过系统分享面板发送或保存文件时，您选择的应用、服务或收件人会收到相应的 PDF 或 PNG 文件及文件名。文件可能包含标注和绘画。请核对分享目标及导出选项。删除此设备乐谱不能撤回已发送的文件。")
            ] : [
                ("1. Your connected desktop library", "To verify the device and sync scores, the app sends your computer the device name, pairing request, score and version identifiers, resource requests, and annotations and drawings due for sync. The computer sees the connection address. After approval the app checks imported scores automatically. Revoke access on the computer."),
                ("2. Other desktop users and AI assistants", "Authorized users with access to the score may see synced annotations and drawings. An AI assistant enabled on the computer may read annotations as prompts. Whether these reach an external service depends on the tools and settings on that computer. Ask the library administrator before entering sensitive content."),
                ("3. Ossia website and public resources", "When you visit ossia.apporz.com, import or update public scores, or download their sounds, the content server receives your IP address and the requested path to deliver the page or file. Public score update requests exclude your annotation text and drawing strokes."),
                ("4. GitHub feedback", "When you choose Report an issue, the browser sends GitHub the network information needed to open the page. Your issues, account details and attachments may be public. Remove personal information, private scores and credentials before submitting. GitHub handles this information under its privacy statement."),
                ("5. Sharing destinations you select", "When you send or save files through the system share sheet, the selected app, service or recipient receives the PDF or PNG files and file names. Files may include annotations and drawings. Check the destination and export options. Deleting a local score cannot recall files already sent.")
            ]
        }
    }
}
