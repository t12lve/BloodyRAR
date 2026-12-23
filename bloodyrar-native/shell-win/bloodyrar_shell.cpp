// BloodyRAR 2.0.2 — Native Windows 11 File Explorer Primary Context Menu Extension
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

static std::vector<std::wstring> CollectPaths(IShellItemArray* items, DWORD limit = MAXDWORD) {
    std::vector<std::wstring> paths;
    if (!items) return paths;
    DWORD count = 0;
    if (FAILED(items->GetCount(&count)) || count == 0) return paths;
    for (DWORD i = 0; i < count && i < limit; ++i) {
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

// Même nom que celui que créera BloodyRAR.exe : "X.zip", puis "X (2).zip" si X.zip existe.
static std::wstring QuickZipName(const std::wstring& path) {
    std::wstring leaf = LeafName(path);
    std::wstring dir = path.substr(0, path.size() - leaf.size());
    size_t dot = leaf.find_last_of(L'.');
    std::wstring base = (dot != std::wstring::npos && dot > 0 && !PathIsDirectoryW(path.c_str()))
        ? leaf.substr(0, dot)
        : leaf;
    if (base.empty()) base = L"Archive_BloodyRAR";
    std::wstring name = base + L".zip";
    for (int n = 2; n < 100 && GetFileAttributesW((dir + name).c_str()) != INVALID_FILE_ATTRIBUTES; ++n) {
        name = base + L" (" + std::to_wstring(n) + L").zip";
    }
    return name;
}

// Une ligne de commande Windows est limitée à 32 767 caractères : au-delà, la sélection
// passe par un fichier UTF-8 (un chemin par ligne) que BloodyRAR.exe lit puis supprime.
static std::wstring WriteSelectionFile(const std::vector<std::wstring>& paths) {
    wchar_t dir[MAX_PATH + 1] = {};
    wchar_t file[MAX_PATH + 1] = {};
    if (!GetTempPathW(MAX_PATH, dir) || !GetTempFileNameW(dir, L"brr", 0, file)) return L"";
    std::string utf8;
    for (const auto& p : paths) {
        int wide = static_cast<int>(p.size());
        int len = WideCharToMultiByte(CP_UTF8, 0, p.c_str(), wide, nullptr, 0, nullptr, nullptr);
        if (len <= 0) continue;
        size_t start = utf8.size();
        utf8.resize(start + static_cast<size_t>(len));
        WideCharToMultiByte(CP_UTF8, 0, p.c_str(), wide, &utf8[start], len, nullptr, nullptr);
        utf8 += '\n';
    }
    HANDLE h = CreateFileW(file, GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (h == INVALID_HANDLE_VALUE) return L"";
    DWORD written = 0;
    BOOL ok = WriteFile(h, utf8.data(), static_cast<DWORD>(utf8.size()), &written, nullptr);
    CloseHandle(h);
    if (!ok || written != utf8.size()) {
        DeleteFileW(file);
        return L"";
    }
    return file;
}

static void LaunchBloodyRar(const std::wstring& flag, const std::vector<std::wstring>& paths) {
    std::wstring exe = GetBloodyRarExePath();
    std::wstring cmd = L"\"" + exe + L"\"";
    if (!flag.empty()) {
        cmd += L" " + flag;
    }
    std::wstring args;
    std::wstring list;
    for (const auto& p : paths) {
        // "D:\" : l'antislash final échapperait le guillemet, il faut le doubler.
        args += L" \"" + p + (p.back() == L'\\' ? L"\\\"" : L"\"");
    }
    if (cmd.size() + args.size() > 30000) {
        list = WriteSelectionFile(paths);
        if (list.empty()) return;
        args = L" \"@" + list + L"\"";
    }
    cmd += args;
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
        // Sans cela, la fenêtre s'ouvre derrière l'Explorateur.
        AllowSetForegroundWindow(pi.dwProcessId);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    } else if (!list.empty()) {
        DeleteFileW(list.c_str());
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

    // Aucune exception C++ (bad_alloc) ne doit franchir la frontière COM : elle tuerait l'hôte.
    IFACEMETHODIMP GetTitle(IShellItemArray* items, PWSTR* ppszName) override try {
        if (!ppszName) return E_POINTER;
        *ppszName = nullptr;
        std::wstring label = title_;
        auto paths = CollectPaths(items, 1);
        if (!paths.empty()) {
            if (action_ == SubAction::ExtractToFolder) {
                label = L"Extraire vers \"" + StripArchiveExt(LeafName(paths[0])) + L"\\\"";
            } else if (action_ == SubAction::QuickZip) {
                label = L"Ajouter \u00e0 \"" + QuickZipName(paths[0]) + L"\"";
            }
        }
        return SHStrDupW(label.c_str(), ppszName);
    } catch (...) {
        return E_OUTOFMEMORY;
    }

    IFACEMETHODIMP GetIcon(IShellItemArray*, PWSTR* ppszIcon) override try {
        if (!ppszIcon) return E_POINTER;
        *ppszIcon = nullptr;
        std::wstring icon = GetIconSpec();
        return SHStrDupW(icon.c_str(), ppszIcon);
    } catch (...) {
        return E_OUTOFMEMORY;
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

    IFACEMETHODIMP GetState(IShellItemArray* items, BOOL, EXPCMDSTATE* pCmdState) override try {
        if (!pCmdState) return E_POINTER;
        *pCmdState = ECS_HIDDEN;
        auto paths = CollectPaths(items, 1);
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
    } catch (...) {
        return E_OUTOFMEMORY;
    }

    IFACEMETHODIMP Invoke(IShellItemArray* items, IBindCtx*) override try {
        LaunchBloodyRar(flag_, CollectPaths(items));
        return S_OK;
    } catch (...) {
        return E_OUTOFMEMORY;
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

    IFACEMETHODIMP Clone(IEnumExplorerCommand** ppenum) override try {
        if (!ppenum) return E_POINTER;
        *ppenum = nullptr;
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
    } catch (...) {
        return E_OUTOFMEMORY;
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

    IFACEMETHODIMP GetIcon(IShellItemArray*, PWSTR* ppszIcon) override try {
        if (!ppszIcon) return E_POINTER;
        *ppszIcon = nullptr;
        std::wstring icon = GetIconSpec();
        return SHStrDupW(icon.c_str(), ppszIcon);
    } catch (...) {
        return E_OUTOFMEMORY;
    }

    IFACEMETHODIMP GetToolTip(IShellItemArray*, PWSTR* ppszInfotip) override {
        if (!ppszInfotip) return E_POINTER;
        return SHStrDupW(L"BloodyRAR \u2014 Extraire ou compresser des archives", ppszInfotip);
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

    IFACEMETHODIMP Invoke(IShellItemArray* items, IBindCtx*) override try {
        LaunchBloodyRar(L"--open", CollectPaths(items));
        return S_OK;
    } catch (...) {
        return E_OUTOFMEMORY;
    }

    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* pFlags) override {
        if (!pFlags) return E_POINTER;
        *pFlags = ECF_HASSUBCOMMANDS;
        return S_OK;
    }

    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** ppEnum) override try {
        if (!ppEnum) return E_POINTER;
        *ppEnum = nullptr;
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
    } catch (...) {
        return E_OUTOFMEMORY;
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
