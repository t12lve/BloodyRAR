// BloodyRAR 2.0.1 — Native Windows 11 File Explorer Primary Context Menu Extension
// Implements IExplorerCommand + IEnumExplorerCommand + IClassFactory in pure Win32 C++ (zero external CRT DLLs).
// Registered via Sparse MSIX (windows.fileExplorerContextMenus + windows.comServer) so "BloodyRAR >"
// appears directly in the Windows 11 primary right-click menu right above "Afficher d'autres options".

#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN

#include <windows.h>
#include <shobjidl_core.h>
#include <shlwapi.h>
#include <objbase.h>
#include <new>
#include <string>
#include <vector>
#include <atomic>
#include <cwctype>

// CLSID_BloodyRarRootCommand = {A71B00D1-7A42-4D9E-9F11-B100D7000001}
static const GUID CLSID_BloodyRarRootCommand =
    { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x00, 0x01 } };

// Canonical GUIDs for subcommands
static const GUID GUID_CmdOpen          = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x01 } };
static const GUID GUID_CmdExtractDialog = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x02 } };
static const GUID GUID_CmdExtractFolder = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x03 } };
static const GUID GUID_CmdExtractHere   = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x04 } };
static const GUID GUID_CmdTest          = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x05 } };
static const GUID GUID_CmdAddDialog     = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x06 } };
static const GUID GUID_CmdQuickZip      = { 0xA71B00D1, 0x7A42, 0x4D9E, { 0x9F, 0x11, 0xB1, 0x00, 0xD7, 0x00, 0x01, 0x07 } };

static HINSTANCE g_hInst = nullptr;
static std::atomic<long> g_cDllRef{ 0 };

static std::wstring GetInstallDir() {
    wchar_t buf[MAX_PATH * 2] = {};
    DWORD len = GetModuleFileNameW(g_hInst, buf, static_cast<DWORD>(sizeof(buf) / sizeof(buf[0])));
    if (len == 0) return L"";
    std::wstring path(buf, len);
    size_t slash = path.find_last_of(L"\\/");
    return (slash == std::wstring::npos) ? L"" : path.substr(0, slash);
}

static std::wstring GetBloodyRarExePath() {
    std::wstring dir = GetInstallDir();
    if (dir.empty()) return L"BloodyRAR.exe";
    return dir + L"\\BloodyRAR.exe";
}

static std::wstring GetIconSpec() {
    return GetBloodyRarExePath() + L",0";
}

static std::wstring ToLower(const std::wstring& s) {
    std::wstring out = s;
    for (auto& ch : out) ch = static_cast<wchar_t>(towlower(ch));
    return out;
}

static bool EndsWith(const std::wstring& str, const std::wstring& suffix) {
    if (str.size() < suffix.size()) return false;
    return str.compare(str.size() - suffix.size(), suffix.size(), suffix) == 0;
}

static bool IsArchiveFile(const std::wstring& path) {
    std::wstring low = ToLower(path);
    static const wchar_t* exts[] = {
        L".zip", L".rar", L".7z", L".tar", L".gz", L".tgz",
        L".tar.gz", L".zst", L".tzst", L".tar.zst", L".cbz", L".cbr", L".jar"
    };
    for (const wchar_t* ext : exts) {
        if (EndsWith(low, ext)) return true;
    }
    return false;
}

static std::wstring LeafName(const std::wstring& path) {
    size_t pos = path.find_last_of(L"\\/");
    return (pos == std::wstring::npos) ? path : path.substr(pos + 1);
}

static std::wstring StripArchiveExt(const std::wstring& name) {
    std::wstring low = ToLower(name);
    static const wchar_t* exts[] = {
        L".tar.gz", L".tar.zst", L".tgz", L".tzst",
        L".zip", L".rar", L".7z", L".tar", L".gz", L".zst", L".cbz", L".cbr", L".jar"
    };
    for (const wchar_t* ext : exts) {
        size_t elen = wcslen(ext);
        if (low.size() > elen && EndsWith(low, ext)) {
            return name.substr(0, name.size() - elen);
        }
    }
    return name;
}

static std::vector<std::wstring> CollectPaths(IShellItemArray* items) {
    std::vector<std::wstring> paths;
    if (!items) return paths;
    DWORD count = 0;
    if (FAILED(items->GetCount(&count)) || count == 0) return paths;
    for (DWORD i = 0; i < count; ++i) {
        IShellItem* item = nullptr;
        if (SUCCEEDED(items->GetItemAt(i, &item)) && item) {
            PWSTR raw = nullptr;
            if (SUCCEEDED(item->GetDisplayName(SIGDN_FILESYSPATH, &raw)) && raw) {
                paths.emplace_back(raw);
                CoTaskMemFree(raw);
            }
            item->Release();
        }
    }
    return paths;
}

static void LaunchBloodyRar(const std::wstring& flag, const std::vector<std::wstring>& paths) {
    std::wstring exe = GetBloodyRarExePath();
    std::wstring cmd = L"\"" + exe + L"\"";
    if (!flag.empty()) {
        cmd += L" " + flag;
    }
    for (const auto& p : paths) {
        cmd += L" \"" + p + L"\"";
    }
    std::vector<wchar_t> mutableCmd(cmd.begin(), cmd.end());
    mutableCmd.push_back(L'\0');

    STARTUPINFOW si{};
    si.cb = sizeof(si);
    PROCESS_INFORMATION pi{};
    if (CreateProcessW(
            exe.c_str(),
            mutableCmd.data(),
            nullptr,
            nullptr,
            FALSE,
            0,
            nullptr,
            nullptr,
            &si,
            &pi)) {
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
}

enum class SubAction {
    Open,
    ExtractDialog,
    ExtractToFolder,
    ExtractHere,
    TestArchive,
    AddDialog,
    QuickZip,
};

class BloodyRarSubCommand final : public IExplorerCommand {
    std::atomic<long> ref_count_{ 1 };
    SubAction action_;
    std::wstring title_;
    std::wstring flag_;
    GUID canonical_;

public:
    BloodyRarSubCommand(SubAction action, std::wstring title, std::wstring flag, GUID canonical)
        : action_(action), title_(std::move(title)), flag_(std::move(flag)), canonical_(canonical) {
        g_cDllRef.fetch_add(1);
    }

    ~BloodyRarSubCommand() {
        g_cDllRef.fetch_sub(1);
    }

    IFACEMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IExplorerCommand) {
            *ppv = static_cast<IExplorerCommand*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }

    IFACEMETHODIMP_(ULONG) AddRef() override {
        return static_cast<ULONG>(ref_count_.fetch_add(1) + 1);
    }

    IFACEMETHODIMP_(ULONG) Release() override {
        long c = ref_count_.fetch_sub(1) - 1;
        if (c == 0) delete this;
        return static_cast<ULONG>(c);
    }

    IFACEMETHODIMP GetTitle(IShellItemArray* items, PWSTR* ppszName) override {
        if (!ppszName) return E_POINTER;
        std::wstring label = title_;
        auto paths = CollectPaths(items);
        if (!paths.empty()) {
            std::wstring leaf = LeafName(paths[0]);
            if (action_ == SubAction::ExtractToFolder) {
                std::wstring stem = StripArchiveExt(leaf);
                label = L"Extraire vers \"" + stem + L"\\\"";
            } else if (action_ == SubAction::QuickZip) {
                size_t dot = leaf.find_last_of(L'.');
                std::wstring base = (dot != std::wstring::npos && dot > 0 && !PathIsDirectoryW(paths[0].c_str()))
                    ? leaf.substr(0, dot)
                    : leaf;
                label = L"Ajouter \u00e0 \"" + base + L".zip\"";
            }
        }
        return SHStrDupW(label.c_str(), ppszName);
    }

    IFACEMETHODIMP GetIcon(IShellItemArray*, PWSTR* ppszIcon) override {
        if (!ppszIcon) return E_POINTER;
        std::wstring icon = GetIconSpec();
        return SHStrDupW(icon.c_str(), ppszIcon);
    }

    IFACEMETHODIMP GetToolTip(IShellItemArray*, PWSTR* ppszInfotip) override {
        if (ppszInfotip) *ppszInfotip = nullptr;
        return E_NOTIMPL;
    }

    IFACEMETHODIMP GetCanonicalName(GUID* pguidCommandName) override {
        if (!pguidCommandName) return E_POINTER;
        *pguidCommandName = canonical_;
        return S_OK;
    }

    IFACEMETHODIMP GetState(IShellItemArray* items, BOOL, EXPCMDSTATE* pCmdState) override {
        if (!pCmdState) return E_POINTER;
        auto paths = CollectPaths(items);
        bool has_selection = !paths.empty();
        bool is_archive = has_selection && IsArchiveFile(paths[0]);
        switch (action_) {
            case SubAction::Open:
                *pCmdState = ECS_ENABLED;
                break;
            case SubAction::ExtractDialog:
            case SubAction::ExtractToFolder:
            case SubAction::ExtractHere:
            case SubAction::TestArchive:
                *pCmdState = is_archive ? ECS_ENABLED : ECS_HIDDEN;
                break;
            case SubAction::AddDialog:
            case SubAction::QuickZip:
                *pCmdState = has_selection ? ECS_ENABLED : ECS_HIDDEN;
                break;
        }
        return S_OK;
    }

    IFACEMETHODIMP Invoke(IShellItemArray* items, IBindCtx*) override {
        auto paths = CollectPaths(items);
        LaunchBloodyRar(flag_, paths);
        return S_OK;
    }

    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* pFlags) override {
        if (!pFlags) return E_POINTER;
        *pFlags = ECF_DEFAULT;
        return S_OK;
    }

    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** ppEnum) override {
        if (ppEnum) *ppEnum = nullptr;
        return E_NOTIMPL;
    }
};

class BloodyRarEnumCommands final : public IEnumExplorerCommand {
    std::atomic<long> ref_count_{ 1 };
    std::vector<IExplorerCommand*> commands_;
    size_t index_{ 0 };

public:
    explicit BloodyRarEnumCommands(std::vector<IExplorerCommand*> cmds)
        : commands_(std::move(cmds)) {
        g_cDllRef.fetch_add(1);
    }

    ~BloodyRarEnumCommands() {
        for (auto* c : commands_) {
            if (c) c->Release();
        }
        g_cDllRef.fetch_sub(1);
    }

    IFACEMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IEnumExplorerCommand) {
            *ppv = static_cast<IEnumExplorerCommand*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }

    IFACEMETHODIMP_(ULONG) AddRef() override {
        return static_cast<ULONG>(ref_count_.fetch_add(1) + 1);
    }

    IFACEMETHODIMP_(ULONG) Release() override {
        long c = ref_count_.fetch_sub(1) - 1;
        if (c == 0) delete this;
        return static_cast<ULONG>(c);
    }

    IFACEMETHODIMP Next(ULONG celt, IExplorerCommand** pUICommand, ULONG* pceltFetched) override {
        if (!pUICommand) return E_POINTER;
        ULONG fetched = 0;
        while (fetched < celt && index_ < commands_.size()) {
            commands_[index_]->AddRef();
            pUICommand[fetched] = commands_[index_];
            ++fetched;
            ++index_;
        }
        if (pceltFetched) *pceltFetched = fetched;
        return (fetched == celt) ? S_OK : S_FALSE;
    }

    IFACEMETHODIMP Skip(ULONG celt) override {
        index_ = (index_ + celt <= commands_.size()) ? (index_ + celt) : commands_.size();
        return (index_ < commands_.size()) ? S_OK : S_FALSE;
    }

    IFACEMETHODIMP Reset() override {
        index_ = 0;
        return S_OK;
    }

    IFACEMETHODIMP Clone(IEnumExplorerCommand** ppenum) override {
        if (!ppenum) return E_POINTER;
        std::vector<IExplorerCommand*> copy;
        copy.reserve(commands_.size());
        for (auto* c : commands_) {
            c->AddRef();
            copy.push_back(c);
        }
        auto* cloned = new (std::nothrow) BloodyRarEnumCommands(std::move(copy));
        if (!cloned) return E_OUTOFMEMORY;
        cloned->index_ = index_;
        *ppenum = cloned;
        return S_OK;
    }
};

class BloodyRarRootCommand final : public IExplorerCommand {
    std::atomic<long> ref_count_{ 1 };

public:
    BloodyRarRootCommand() {
        g_cDllRef.fetch_add(1);
    }

    ~BloodyRarRootCommand() {
        g_cDllRef.fetch_sub(1);
    }

    IFACEMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IExplorerCommand) {
            *ppv = static_cast<IExplorerCommand*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }

    IFACEMETHODIMP_(ULONG) AddRef() override {
        return static_cast<ULONG>(ref_count_.fetch_add(1) + 1);
    }

    IFACEMETHODIMP_(ULONG) Release() override {
        long c = ref_count_.fetch_sub(1) - 1;
        if (c == 0) delete this;
        return static_cast<ULONG>(c);
    }

    IFACEMETHODIMP GetTitle(IShellItemArray*, PWSTR* ppszName) override {
        if (!ppszName) return E_POINTER;
        return SHStrDupW(L"BloodyRAR", ppszName);
    }

    IFACEMETHODIMP GetIcon(IShellItemArray*, PWSTR* ppszIcon) override {
        if (!ppszIcon) return E_POINTER;
        std::wstring icon = GetIconSpec();
        return SHStrDupW(icon.c_str(), ppszIcon);
    }

    IFACEMETHODIMP GetToolTip(IShellItemArray*, PWSTR* ppszInfotip) override {
        if (!ppszInfotip) return E_POINTER;
        return SHStrDupW(L"BloodyRAR — Extraire ou compresser des archives", ppszInfotip);
    }

    IFACEMETHODIMP GetCanonicalName(GUID* pguidCommandName) override {
        if (!pguidCommandName) return E_POINTER;
        *pguidCommandName = CLSID_BloodyRarRootCommand;
        return S_OK;
    }

    IFACEMETHODIMP GetState(IShellItemArray*, BOOL, EXPCMDSTATE* pCmdState) override {
        if (!pCmdState) return E_POINTER;
        *pCmdState = ECS_ENABLED;
        return S_OK;
    }

    IFACEMETHODIMP Invoke(IShellItemArray* items, IBindCtx*) override {
        auto paths = CollectPaths(items);
        LaunchBloodyRar(L"--open", paths);
        return S_OK;
    }

    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* pFlags) override {
        if (!pFlags) return E_POINTER;
        *pFlags = ECF_HASSUBCOMMANDS;
        return S_OK;
    }

    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** ppEnum) override {
        if (!ppEnum) return E_POINTER;
        std::vector<IExplorerCommand*> subs;
        subs.push_back(new BloodyRarSubCommand(SubAction::Open, L"Ouvrir avec BloodyRAR", L"--open", GUID_CmdOpen));
        subs.push_back(new BloodyRarSubCommand(SubAction::ExtractDialog, L"Extraire les fichiers...", L"--extract-dialog", GUID_CmdExtractDialog));
        subs.push_back(new BloodyRarSubCommand(SubAction::ExtractToFolder, L"Extraire vers un dossier", L"--extract-to-folder", GUID_CmdExtractFolder));
        subs.push_back(new BloodyRarSubCommand(SubAction::ExtractHere, L"Extraire ici", L"--extract-here", GUID_CmdExtractHere));
        subs.push_back(new BloodyRarSubCommand(SubAction::TestArchive, L"Tester l'archive", L"--test", GUID_CmdTest));
        subs.push_back(new BloodyRarSubCommand(SubAction::AddDialog, L"Ajouter \u00e0 l'archive...", L"--add-dialog", GUID_CmdAddDialog));
        subs.push_back(new BloodyRarSubCommand(SubAction::QuickZip, L"Ajouter \u00e0 l'archive .zip", L"--quick-zip", GUID_CmdQuickZip));
        auto* enumerator = new (std::nothrow) BloodyRarEnumCommands(std::move(subs));
        if (!enumerator) return E_OUTOFMEMORY;
        *ppEnum = enumerator;
        return S_OK;
    }
};

class BloodyRarClassFactory final : public IClassFactory {
    std::atomic<long> ref_count_{ 1 };

public:
    BloodyRarClassFactory() {
        g_cDllRef.fetch_add(1);
    }

    ~BloodyRarClassFactory() {
        g_cDllRef.fetch_sub(1);
    }

    IFACEMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IClassFactory) {
            *ppv = static_cast<IClassFactory*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }

    IFACEMETHODIMP_(ULONG) AddRef() override {
        return static_cast<ULONG>(ref_count_.fetch_add(1) + 1);
    }

    IFACEMETHODIMP_(ULONG) Release() override {
        long c = ref_count_.fetch_sub(1) - 1;
        if (c == 0) delete this;
        return static_cast<ULONG>(c);
    }

    IFACEMETHODIMP CreateInstance(IUnknown* pUnkOuter, REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (pUnkOuter != nullptr) return CLASS_E_NOAGGREGATION;
        auto* cmd = new (std::nothrow) BloodyRarRootCommand();
        if (!cmd) return E_OUTOFMEMORY;
        HRESULT hr = cmd->QueryInterface(riid, ppv);
        cmd->Release();
        return hr;
    }

    IFACEMETHODIMP LockServer(BOOL fLock) override {
        if (fLock) g_cDllRef.fetch_add(1);
        else g_cDllRef.fetch_sub(1);
        return S_OK;
    }
};

BOOL APIENTRY DllMain(HMODULE hModule, DWORD ul_reason_for_call, LPVOID) {
    if (ul_reason_for_call == DLL_PROCESS_ATTACH) {
        g_hInst = hModule;
        DisableThreadLibraryCalls(hModule);
    }
    return TRUE;
}

STDAPI DllGetClassObject(REFCLSID rclsid, REFIID riid, void** ppv) {
    if (!ppv) return E_POINTER;
    *ppv = nullptr;
    if (!IsEqualCLSID(rclsid, CLSID_BloodyRarRootCommand)) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    auto* factory = new (std::nothrow) BloodyRarClassFactory();
    if (!factory) return E_OUTOFMEMORY;
    HRESULT hr = factory->QueryInterface(riid, ppv);
    factory->Release();
    return hr;
}

STDAPI DllCanUnloadNow() {
    return (g_cDllRef.load() == 0) ? S_OK : S_FALSE;
}
