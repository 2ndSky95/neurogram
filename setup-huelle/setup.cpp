// Neurogram – custom installer shell ("Huelle") in the Neurogram design.
// Shows the pages designed in seiten.html and screenshotted by render.js (welcome, progress, done, updated, error),
// runs the Tauri NSIS installer (appended to this file) silently and elevated (per-machine, %ProgramFiles%\Neurogram)
// and shows the progress. With /S there is no UI: the payload runs silently with the same arguments.
//
// Appended data at the end of the file (before an optional Authenticode signature):
//   [files ...][table: per entry u16 name length, name (UTF-8), u64 offset, u64 size][u32 count][u64 table offset]["NEUROPK1"]
// Build: node setup-huelle/bauen.js
#define _WIN32_WINNT 0x0A00
#define WINVER 0x0A00
#ifndef UNICODE
#define UNICODE
#endif
#include <windows.h>
#include <windowsx.h>
#include <shlwapi.h>
#include <shellapi.h>
#include <dwmapi.h>
#include <objidl.h>
#include <gdiplus.h>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <map>
#include <string>
#include <vector>

using namespace Gdiplus;

// ---------- appended data at the end of the file ----------
struct Entry { uint64_t off = 0, size = 0; };
static HANDLE g_self = INVALID_HANDLE_VALUE;
static std::map<std::string, Entry> g_pack;

static bool ReadAt(uint64_t off, void* buf, DWORD n) {
    LARGE_INTEGER li; li.QuadPart = (LONGLONG)off;
    if (!SetFilePointerEx(g_self, li, nullptr, FILE_BEGIN)) return false;
    DWORD got = 0;
    return ReadFile(g_self, buf, n, &got, nullptr) && got == n;
}

static bool OpenPack() {
    wchar_t me[MAX_PATH * 2];
    if (!GetModuleFileNameW(nullptr, me, MAX_PATH * 2)) return false;
    g_self = CreateFileW(me, GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (g_self == INVALID_HANDLE_VALUE) return false;
    LARGE_INTEGER fs; GetFileSizeEx(g_self, &fs);
    uint64_t end = (uint64_t)fs.QuadPart;
    // signature (security directory) sits behind the data -> end = its start
    uint32_t peOff = 0; uint16_t magic = 0;
    if (ReadAt(0x3C, &peOff, 4) && ReadAt(peOff + 24, &magic, 2)) {
        uint32_t dirOff = peOff + 24 + (magic == 0x20b ? 144 : 128);
        uint32_t sec[2] = {0, 0};
        if (ReadAt(dirOff, sec, 8) && sec[0] && sec[1] && sec[0] < end) end = sec[0];
    }
    if (end < 20) return false;
    uint8_t tail[20];
    if (!ReadAt(end - 20, tail, 20) || memcmp(tail + 12, "NEUROPK1", 8) != 0) return false;
    uint32_t count; uint64_t tableOff;
    memcpy(&count, tail, 4); memcpy(&tableOff, tail + 4, 8);
    if (count > 200 || tableOff >= end) return false;
    std::vector<uint8_t> tab((size_t)(end - 20 - tableOff));
    if (tab.empty() || !ReadAt(tableOff, tab.data(), (DWORD)tab.size())) return false;
    size_t p = 0;
    for (uint32_t i = 0; i < count; i++) {
        if (p + 2 > tab.size()) return false;
        uint16_t n; memcpy(&n, &tab[p], 2); p += 2;
        if (p + n + 16 > tab.size()) return false;
        std::string name((char*)&tab[p], n); p += n;
        Entry e; memcpy(&e.off, &tab[p], 8); memcpy(&e.size, &tab[p + 8], 8); p += 16;
        if (e.off + e.size > tableOff) return false;
        g_pack[name] = e;
    }
    return g_pack.count("paket.exe") == 1;
}

static std::vector<uint8_t> ReadEntry(const std::string& name) {
    auto it = g_pack.find(name);
    if (it == g_pack.end() || it->second.size > 64u * 1024 * 1024) return {};
    std::vector<uint8_t> v((size_t)it->second.size);
    if (!v.empty() && !ReadAt(it->second.off, v.data(), (DWORD)v.size())) return {};
    return v;
}

// write an entry to a file; reports progress 0..1
static bool ExtractEntry(const std::string& name, const std::wstring& path, volatile float* progress) {
    auto it = g_pack.find(name);
    if (it == g_pack.end()) return false;
    HANDLE out = CreateFileW(path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (out == INVALID_HANDLE_VALUE) return false;
    std::vector<uint8_t> buf(1 << 20);
    uint64_t done = 0, total = it->second.size;
    bool ok = true;
    while (done < total) {
        DWORD n = (DWORD)std::min<uint64_t>(buf.size(), total - done), w = 0;
        if (!ReadAt(it->second.off + done, buf.data(), n) || !WriteFile(out, buf.data(), n, &w, nullptr) || w != n) { ok = false; break; }
        done += n;
        if (progress) *progress = (float)done / (float)total;
    }
    CloseHandle(out);
    return ok;
}

static std::wstring TempDir() {
    wchar_t t[MAX_PATH]; GetTempPathW(MAX_PATH, t);
    std::wstring d = std::wstring(t) + L"Neurogram-Setup-" + std::to_wstring(GetCurrentProcessId());
    CreateDirectoryW(d.c_str(), nullptr);
    return d;
}

// Per-machine install folder of the Tauri NSIS installer: %ProgramFiles%\Neurogram
static std::wstring InstallDir() {
    wchar_t buf[MAX_PATH];
    DWORD n = GetEnvironmentVariableW(L"ProgramFiles", buf, MAX_PATH);
    if (!n || n >= MAX_PATH) return L"";
    return std::wstring(buf) + L"\\Neurogram";
}

static std::wstring AppExe() { std::wstring d = InstallDir(); return d.empty() ? d : d + L"\\neurogram.exe"; }
static bool Exists(const std::wstring& p) { return !p.empty() && GetFileAttributesW(p.c_str()) != INVALID_FILE_ATTRIBUTES; }

// Start the payload elevated (UAC). Returns the process handle or nullptr (GetLastError: ERROR_CANCELLED = user said no).
static HANDLE RunElevated(HWND owner, const std::wstring& exe, const std::wstring& params, const std::wstring& dir) {
    SHELLEXECUTEINFOW sei{sizeof sei};
    sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    sei.hwnd = owner;   // UAC prompt belongs to our window (comes to the front)
    sei.lpVerb = L"runas";
    sei.lpFile = exe.c_str();
    sei.lpParameters = params.c_str();
    sei.lpDirectory = dir.c_str();
    sei.nShow = SW_HIDE;
    if (!ShellExecuteExW(&sei)) return nullptr;
    if (!sei.hProcess) { SetLastError(ERROR_INVALID_HANDLE); return nullptr; }
    return sei.hProcess;
}

static uint64_t DirSize(const std::wstring& dir, int depth = 0) {
    if (depth > 12) return 0;
    WIN32_FIND_DATAW fd;
    HANDLE h = FindFirstFileW((dir + L"\\*").c_str(), &fd);
    if (h == INVALID_HANDLE_VALUE) return 0;
    uint64_t s = 0;
    do {
        if (!wcscmp(fd.cFileName, L".") || !wcscmp(fd.cFileName, L"..")) continue;
        if (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) { if (!(fd.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT)) s += DirSize(dir + L"\\" + fd.cFileName, depth + 1); }
        else s += ((uint64_t)fd.nFileSizeHigh << 32) | fd.nFileSizeLow;
    } while (FindNextFileW(h, &fd));
    FindClose(h);
    return s;
}

// ---------- Silent (/S): run the payload elevated with the same arguments ----------
static int RunSilent() {
    std::wstring dir = TempDir(), exe = dir + L"\\Neurogram-Paket.exe";
    if (!ExtractEntry("paket.exe", exe, nullptr)) return 2;
    HANDLE proc = RunElevated(nullptr, exe, PathGetArgsW(GetCommandLineW()), dir);
    if (!proc) { DWORD e = GetLastError(); DeleteFileW(exe.c_str()); RemoveDirectoryW(dir.c_str()); return e == ERROR_CANCELLED ? 1223 : 3; }
    WaitForSingleObject(proc, INFINITE);
    DWORD code = 1; GetExitCodeProcess(proc, &code);
    CloseHandle(proc);
    DeleteFileW(exe.c_str()); RemoveDirectoryW(dir.c_str());
    return (int)code;
}

// ---------- UI ----------
enum Page { P_START, P_RUN, P_DONE, P_DONE2, P_FAIL, P_COUNT };   // P_DONE2 = done, Neurogram was already installed (update)
static const char* PAGE_NAMES[P_COUNT] = {"start", "laeuft", "fertig", "fertig2", "fehler"};
struct Hit { std::string name; RectF r; };
struct Hov { std::string name; RectF r; Bitmap* src = nullptr; Bitmap* scaled = nullptr; };
struct PageData { Bitmap* src = nullptr; Bitmap* scaled = nullptr; std::vector<Hit> hits; std::vector<Hov> hovs; };
static PageData g_pages[P_COUNT];
static const float BASE_W = 620, BASE_H = 420;

static HWND g_wnd;
static Page g_page = P_START;
static float g_scale = 1;
static std::string g_hover;
static bool g_tracking = false;
static volatile float g_progress = 0;   // 0..1, from the install thread
static float g_shown = 0;               // shown value (smoothed)
static DWORD g_failCode = 0;
static std::wstring g_failText;
static std::wstring g_note;             // short note on the start page (e.g. UAC cancelled)
static bool g_wasInstalled = false;     // neurogram.exe existed before the install -> "Aktualisiert"
static DWORD g_runStart = 0;
static const DWORD FAIL_EXTRACT = 0xE001, FAIL_CANCELLED = 0xE0CC;
static const UINT WM_DONE = WM_APP + 1;
static const UINT_PTR TIMER_ANIM = 1;

static Bitmap* LoadPng(const std::string& name) {
    std::vector<uint8_t> d = ReadEntry(name);
    if (d.empty()) return nullptr;
    IStream* st = SHCreateMemStream(d.data(), (UINT)d.size());
    if (!st) return nullptr;
    Bitmap* tmp = Bitmap::FromStream(st);
    Bitmap* out = nullptr;
    if (tmp && tmp->GetLastStatus() == Ok) {   // copy so the memory stream need not live on
        out = new Bitmap(tmp->GetWidth(), tmp->GetHeight(), PixelFormat32bppPARGB);
        Graphics g(out);
        g.DrawImage(tmp, 0, 0, tmp->GetWidth(), tmp->GetHeight());
    }
    delete tmp;
    st->Release();
    return out;
}

static bool LoadLayout() {
    std::vector<uint8_t> d = ReadEntry("layout.txt");
    if (d.empty()) return false;
    std::string txt(d.begin(), d.end());
    int cur = -1;
    size_t pos = 0;
    while (pos < txt.size()) {
        size_t e = txt.find('\n', pos);
        std::string line = txt.substr(pos, e == std::string::npos ? std::string::npos : e - pos);
        pos = e == std::string::npos ? txt.size() : e + 1;
        char kind[16] = {}, name[32] = {}, file[64] = {};
        float x, y, w, h;
        if (sscanf(line.c_str(), "seite %31s", name) == 1) {
            cur = -1;
            for (int i = 0; i < P_COUNT; i++) if (!strcmp(name, PAGE_NAMES[i])) cur = i;
            if (cur >= 0) g_pages[cur].src = LoadPng(std::string(name) + ".png");
        } else if (cur >= 0 && sscanf(line.c_str(), "%15s %31s %f %f %f %f %63s", kind, name, &x, &y, &w, &h, file) >= 6) {
            if (!strcmp(kind, "hit")) g_pages[cur].hits.push_back({name, RectF(x, y, w, h)});
            else if (!strcmp(kind, "hov")) { Hov hv; hv.name = name; hv.r = RectF(x, y, w, h); hv.src = LoadPng(file); g_pages[cur].hovs.push_back(hv); }
        }
    }
    for (auto& p : g_pages) if (!p.src) return false;
    return true;
}

static Bitmap* Scaled(Bitmap* src, int w, int h) {
    Bitmap* b = new Bitmap(w, h, PixelFormat32bppPARGB);
    Graphics g(b);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.SetPixelOffsetMode(PixelOffsetModeHighQuality);
    g.SetCompositingMode(CompositingModeSourceCopy);
    ImageAttributes ia; ia.SetWrapMode(WrapModeTileFlipXY);   // no dark edges when downscaling
    g.DrawImage(src, Rect(0, 0, w, h), 0, 0, (INT)src->GetWidth(), (INT)src->GetHeight(), UnitPixel, &ia);
    return b;
}

static void RebuildScaled() {
    for (auto& p : g_pages) {
        delete p.scaled;
        p.scaled = Scaled(p.src, (int)lroundf(BASE_W * g_scale), (int)lroundf(BASE_H * g_scale));
        for (auto& hv : p.hovs) {
            delete hv.scaled; hv.scaled = nullptr;
            if (hv.src) hv.scaled = Scaled(hv.src, (int)lroundf(hv.r.Width * g_scale), (int)lroundf(hv.r.Height * g_scale));
        }
    }
}

static const Hit* FindHit(const char* name) {
    for (auto& h : g_pages[g_page].hits) if (h.name == name) return &h;
    return nullptr;
}

static std::string HitAt(int px, int py) {
    float x = px / g_scale, y = py / g_scale;
    for (auto& h : g_pages[g_page].hits) {
        if (h.name == "bar" || h.name == "pct" || h.name == "msg" || h.name == "note") continue;
        if (h.name == "x" && g_page == P_RUN) continue;   // no closing during the install
        if (h.r.Contains(x, y)) return h.name;
    }
    return "";
}

static void RoundRect(GraphicsPath& p, RectF r, float rad) {
    rad = std::min(rad, std::min(r.Width, r.Height) / 2);
    float d = rad * 2;
    p.AddArc(r.X, r.Y, d, d, 180, 90);
    p.AddArc(r.X + r.Width - d, r.Y, d, d, 270, 90);
    p.AddArc(r.X + r.Width - d, r.Y + r.Height - d, d, d, 0, 90);
    p.AddArc(r.X, r.Y + r.Height - d, d, d, 90, 90);
    p.CloseFigure();
}

static void DrawText(Graphics& g, const std::wstring& s, RectF r, float px, Color c, int style = FontStyleRegular) {
    FontFamily ff(L"Segoe UI");
    Font f(&ff, px * g_scale, style, UnitPixel);
    SolidBrush b(c);
    StringFormat fmt; fmt.SetAlignment(StringAlignmentCenter); fmt.SetLineAlignment(StringAlignmentCenter);
    RectF rr(r.X * g_scale, r.Y * g_scale, r.Width * g_scale, r.Height * g_scale);
    g.DrawString(s.c_str(), -1, &f, rr, &fmt, &b);
}

static void Paint(HDC hdc, int w, int h) {
    Bitmap back(w, h, PixelFormat32bppPARGB);
    Graphics g(&back);
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetTextRenderingHint(TextRenderingHintAntiAliasGridFit);
    PageData& pg = g_pages[g_page];
    g.DrawImage(pg.scaled, 0, 0);
    for (auto& hv : pg.hovs) if (hv.name == g_hover && hv.scaled) g.DrawImage(hv.scaled, (INT)lroundf(hv.r.X * g_scale), (INT)lroundf(hv.r.Y * g_scale));
    if (g_page == P_RUN) {
        if (const Hit* bar = FindHit("bar")) {
            float s = g_scale;
            RectF full(bar->r.X * s, bar->r.Y * s, bar->r.Width * s, bar->r.Height * s);
            float fw = std::max(full.Height, full.Width * g_shown);
            RectF fill(full.X, full.Y, fw, full.Height);
            // glow
            for (int i = 3; i >= 1; i--) {
                GraphicsPath gp; RectF gr = fill; gr.Inflate(i * 2.2f * s, i * 2.2f * s);
                RoundRect(gp, gr, gr.Height / 2);
                SolidBrush gb(Color(16, 90, 169, 255)); g.FillPath(&gb, &gp);
            }
            GraphicsPath p; RoundRect(p, fill, fill.Height / 2);
            LinearGradientBrush lg(PointF(full.X - 1, 0), PointF(full.X + full.Width + 1, 0), Color(255, 79, 156, 255), Color(255, 98, 212, 227));
            Color cols[3] = {Color(255, 79, 156, 255), Color(255, 90, 169, 255), Color(255, 98, 212, 227)};
            REAL posv[3] = {0, 0.5f, 1};
            lg.SetInterpolationColors(cols, posv, 3);
            g.FillPath(&lg, &p);
            // moving sheen
            float t = (GetTickCount() - g_runStart) / 1000.0f;
            float cx = fill.X + fmodf(t * 260 * s, fill.Width + 120 * s) - 60 * s;
            Region clip(&p); g.SetClip(&clip);
            LinearGradientBrush sheen(PointF(cx - 60 * s, 0), PointF(cx + 60 * s, 0), Color(0, 255, 255, 255), Color(0, 255, 255, 255));
            Color sc[3] = {Color(0, 255, 255, 255), Color(90, 255, 255, 255), Color(0, 255, 255, 255)};
            sheen.SetInterpolationColors(sc, posv, 3);
            g.FillRectangle(&sheen, RectF(cx - 60 * s, fill.Y, 120 * s, fill.Height));
            g.ResetClip();
        }
        if (const Hit* pct = FindHit("pct")) DrawText(g, std::to_wstring((int)lroundf(g_shown * 100)) + L" %", pct->r, 12.5f, Color(255, 170, 180, 192), FontStyleBold);
    }
    if (g_page == P_FAIL) if (const Hit* m = FindHit("msg")) DrawText(g, g_failText, m->r, 13, Color(255, 170, 180, 192));
    if (g_page == P_START && !g_note.empty()) if (const Hit* n = FindHit("note")) DrawText(g, g_note, n->r, 12.5f, Color(255, 240, 184, 120));
    Graphics screen(hdc);
    screen.DrawImage(&back, 0, 0);
}

static void SetPage(Page p) { g_page = p; g_hover.clear(); InvalidateRect(g_wnd, nullptr, FALSE); }

static DWORD WINAPI InstallThread(void*) {
    std::wstring dir = TempDir(), exe = dir + L"\\Neurogram-Paket.exe", inst = InstallDir();
    volatile float ex = 0;   // unpack progress (short)
    g_progress = 0;
    // unpack 0..6 %
    bool ok = ExtractEntry("paket.exe", exe, &ex);
    g_progress = 0.06f;
    if (!ok) { DeleteFileW(exe.c_str()); RemoveDirectoryW(dir.c_str()); g_failCode = FAIL_EXTRACT; PostMessageW(g_wnd, WM_DONE, 0, 0); return 0; }
    uint64_t expected = 0;
    { std::vector<uint8_t> d = ReadEntry("info.txt"); std::string s(d.begin(), d.end()); size_t k = s.find("groesse="); if (k != std::string::npos) expected = _strtoui64(s.c_str() + k + 8, nullptr, 10); }
    // per-machine install -> elevated (UAC prompt)
    HANDLE proc = RunElevated(g_wnd, exe, L"/S", dir);
    if (!proc) {
        DWORD e = GetLastError();
        DeleteFileW(exe.c_str()); RemoveDirectoryW(dir.c_str());
        g_failCode = e == ERROR_CANCELLED ? FAIL_CANCELLED : (e ? e : 1);
        PostMessageW(g_wnd, WM_DONE, 0, 0); return 0;
    }
    DWORD start = GetTickCount();
    uint64_t initial = inst.empty() ? 0 : DirSize(inst), low = initial;
    bool dropped = initial < (expected / 2);
    float best = 0.06f;
    while (WaitForSingleObject(proc, 250) == WAIT_TIMEOUT) {
        float t = (GetTickCount() - start) / 1000.0f;
        float byTime = 0.06f + 0.84f * (1 - expf(-t / 9.0f));
        float bySize = 0;
        if (!inst.empty() && expected) {
            uint64_t s = DirSize(inst);
            if (s < low) low = s;
            if (!dropped && low < initial / 2) dropped = true;   // old version was removed, now the new one grows
            if (dropped) bySize = 0.06f + 0.9f * std::min(1.0f, (float)s / (float)expected);
        }
        best = std::max(best, std::min(0.97f, std::max(byTime, bySize)));
        g_progress = best;
    }
    DWORD code = 1; GetExitCodeProcess(proc, &code);
    CloseHandle(proc);
    DeleteFileW(exe.c_str()); RemoveDirectoryW(dir.c_str());
    g_failCode = code;
    if (code == 0) g_progress = 1;
    PostMessageW(g_wnd, WM_DONE, 0, 0);
    return 0;
}

static void StartInstall() {
    static bool checked = false;   // only the state before the first attempt counts
    if (!checked) { g_wasInstalled = Exists(AppExe()); checked = true; }
    g_note.clear();
    g_progress = 0; g_shown = 0; g_failCode = 0; g_runStart = GetTickCount();
    SetPage(P_RUN);
    SetTimer(g_wnd, TIMER_ANIM, 16, nullptr);
    HANDLE t = CreateThread(nullptr, 0, InstallThread, nullptr, 0, nullptr);
    if (t) CloseHandle(t);
}

// Start Neurogram as the normal (non-elevated) user: let the shell (explorer.exe) launch it
static void LaunchApp() {
    std::wstring exe = AppExe();
    if (!Exists(exe)) return;
    wchar_t win[MAX_PATH]; UINT n = GetWindowsDirectoryW(win, MAX_PATH);
    std::wstring explorer = (n && n < MAX_PATH) ? std::wstring(win) + L"\\explorer.exe" : L"explorer.exe";
    std::wstring arg = L"\"" + exe + L"\"";
    ShellExecuteW(nullptr, L"open", explorer.c_str(), arg.c_str(), nullptr, SW_SHOWNORMAL);
}

static void Click(const std::string& h) {
    if (h == "x" || h == "zu") { DestroyWindow(g_wnd); return; }
    if (h != "go") return;
    if (g_page == P_START || g_page == P_FAIL) StartInstall();
    else if (g_page == P_DONE || g_page == P_DONE2) { LaunchApp(); DestroyWindow(g_wnd); }
}

static void ApplyDpi(UINT dpi) {
    g_scale = dpi / 96.0f;
    RebuildScaled();
}

static LRESULT CALLBACK WndProc(HWND w, UINT m, WPARAM wp, LPARAM lp) {
    switch (m) {
    case WM_NCHITTEST: {
        POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)}; ScreenToClient(w, &pt);
        return HitAt(pt.x, pt.y).empty() ? HTCAPTION : HTCLIENT;   // drag anywhere except on buttons
    }
    case WM_MOUSEMOVE: {
        std::string h = HitAt(GET_X_LPARAM(lp), GET_Y_LPARAM(lp));
        if (!g_tracking) { TRACKMOUSEEVENT tme{sizeof tme, TME_LEAVE, w, 0}; TrackMouseEvent(&tme); g_tracking = true; }
        if (h != g_hover) { g_hover = h; InvalidateRect(w, nullptr, FALSE); }
        return 0;
    }
    case WM_MOUSELEAVE: g_tracking = false; if (!g_hover.empty()) { g_hover.clear(); InvalidateRect(w, nullptr, FALSE); } return 0;
    case WM_NCMOUSEMOVE: if (!g_hover.empty()) { g_hover.clear(); InvalidateRect(w, nullptr, FALSE); } break;
    case WM_SETCURSOR: if (LOWORD(lp) == HTCLIENT) { SetCursor(LoadCursor(nullptr, IDC_HAND)); return TRUE; } break;
    case WM_LBUTTONUP: { std::string h = HitAt(GET_X_LPARAM(lp), GET_Y_LPARAM(lp)); if (!h.empty() && h == g_hover) Click(h); return 0; }
    case WM_KEYDOWN:
        if (wp == VK_RETURN && g_page != P_RUN) Click("go");
        else if (wp == VK_ESCAPE && g_page != P_RUN) Click("zu");
        return 0;
    case WM_TIMER:
        if (wp == TIMER_ANIM) {
            float target = g_progress;
            g_shown += (target - g_shown) * 0.12f;
            if (target >= 1 && g_shown > 0.995f) g_shown = 1;
            InvalidateRect(w, nullptr, FALSE);
        }
        return 0;
    case WM_DONE:
        if (g_failCode == 0) {
            // show the full bar briefly, then "Fertig"
            g_progress = 1;
            SetTimer(w, 2, 700, nullptr);
        } else if (g_failCode == FAIL_CANCELLED) {
            // UAC prompt declined: back to the start page with a short note
            KillTimer(w, TIMER_ANIM);
            g_note = L"Abgebrochen. Bitte bei der Windows-Abfrage mit Ja bestätigen.";
            SetPage(P_START);
        } else {
            KillTimer(w, TIMER_ANIM);
            wchar_t buf[240];
            if (g_failCode == FAIL_EXTRACT) swprintf(buf, 240, L"Die Installationsdateien konnten nicht entpackt werden.\nIst genug Speicher frei?");
            else swprintf(buf, 240, L"Der Installer hat mit Code %lu abgebrochen.\nLäuft Neurogram noch? Dann im Tray beenden und nochmal versuchen.", (unsigned long)g_failCode);
            g_failText = buf;
            SetPage(P_FAIL);
            FlashWindow(w, TRUE);
        }
        return 0;
    case WM_DPICHANGED: {
        ApplyDpi(HIWORD(wp));
        RECT* r = (RECT*)lp;
        SetWindowPos(w, nullptr, r->left, r->top, lroundf(BASE_W * g_scale), lroundf(BASE_H * g_scale), SWP_NOZORDER | SWP_NOACTIVATE);
        InvalidateRect(w, nullptr, FALSE);
        return 0;
    }
    case WM_ERASEBKGND: return 1;
    case WM_PAINT: {
        PAINTSTRUCT ps; HDC dc = BeginPaint(w, &ps);
        RECT rc; GetClientRect(w, &rc);
        Paint(dc, rc.right, rc.bottom);
        EndPaint(w, &ps);
        return 0;
    }
    case WM_CLOSE: if (g_page == P_RUN) return 0; break;
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    if (m == WM_TIMER) return 0;
    return DefWindowProcW(w, m, wp, lp);
}

// Timer 2 ("Fertig" after a short pause) goes through the same WndProc – handled here:
static LRESULT CALLBACK WndProcOuter(HWND w, UINT m, WPARAM wp, LPARAM lp) {
    if (m == WM_TIMER && wp == 2) {
        KillTimer(w, 2); KillTimer(w, TIMER_ANIM);
        g_shown = 1; SetPage(g_wasInstalled ? P_DONE2 : P_DONE); FlashWindow(w, TRUE);
        return 0;
    }
    return WndProc(w, m, wp, lp);
}

static void Message(const wchar_t* text) { MessageBoxW(nullptr, text, L"Neurogram Setup", MB_OK | MB_ICONERROR); }

int WINAPI wWinMain(HINSTANCE inst, HINSTANCE, PWSTR, int show) {
    // /S: pass through silently
    int argc = 0; LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    bool silent = false;
    for (int i = 1; i < argc; i++) if (!_wcsicmp(argv[i], L"/S")) silent = true;
    LocalFree(argv);
    if (!OpenPack()) { if (!silent) Message(L"Die Installationsdatei ist beschädigt. Bitte die Datei neu laden."); return 2; }
    if (silent) return RunSilent();

    HANDLE mtx = CreateMutexW(nullptr, TRUE, L"Local\\NeurogramSetupHuelle");
    if (GetLastError() == ERROR_ALREADY_EXISTS) {
        HWND other = FindWindowW(L"NeurogramSetup", nullptr);
        if (other) { ShowWindow(other, SW_RESTORE); SetForegroundWindow(other); }
        return 0;
    }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    GdiplusStartupInput gsi; ULONG_PTR tok;
    GdiplusStartup(&tok, &gsi, nullptr);
    if (!LoadLayout()) { Message(L"Die Installationsdatei ist unvollständig. Bitte die Datei neu laden."); return 2; }

    wchar_t me[MAX_PATH]; GetModuleFileNameW(nullptr, me, MAX_PATH);
    HICON big = nullptr, small = nullptr; ExtractIconExW(me, 0, &big, &small, 1);
    WNDCLASSEXW wc{sizeof wc};
    wc.style = CS_DROPSHADOW; wc.lpfnWndProc = WndProcOuter; wc.hInstance = inst; wc.lpszClassName = L"NeurogramSetup";
    wc.hCursor = LoadCursor(nullptr, IDC_ARROW); wc.hIcon = big; wc.hIconSm = small;
    RegisterClassExW(&wc);

    // window centered on the monitor under the mouse
    POINT cur; GetCursorPos(&cur);
    HMONITOR mon = MonitorFromPoint(cur, MONITOR_DEFAULTTOPRIMARY);
    MONITORINFO mi{sizeof mi}; GetMonitorInfoW(mon, &mi);
    UINT dpiX = 96, dpiY = 96;
    using GetDpiForMonitorFn = HRESULT(WINAPI*)(HMONITOR, int, UINT*, UINT*);
    if (HMODULE sh = LoadLibraryW(L"shcore.dll")) if (auto fn = (GetDpiForMonitorFn)GetProcAddress(sh, "GetDpiForMonitor")) fn(mon, 0, &dpiX, &dpiY);
    g_scale = dpiX / 96.0f;
    int ww = lroundf(BASE_W * g_scale), wh = lroundf(BASE_H * g_scale);
    int x = (mi.rcWork.left + mi.rcWork.right - ww) / 2, y = (mi.rcWork.top + mi.rcWork.bottom - wh) / 2;
    g_wnd = CreateWindowExW(WS_EX_APPWINDOW, L"NeurogramSetup", L"Neurogram Setup", WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, x, y, ww, wh, nullptr, nullptr, inst, nullptr);
    if (!g_wnd) return 3;
    ApplyDpi(GetDpiForWindow(g_wnd));
    if (lroundf(BASE_W * g_scale) != ww) SetWindowPos(g_wnd, nullptr, 0, 0, lroundf(BASE_W * g_scale), lroundf(BASE_H * g_scale), SWP_NOMOVE | SWP_NOZORDER);
    BOOL dark = TRUE; DwmSetWindowAttribute(g_wnd, 20 /*DWMWA_USE_IMMERSIVE_DARK_MODE*/, &dark, sizeof dark);
    int corner = 2 /*DWMWCP_ROUND*/; DwmSetWindowAttribute(g_wnd, 33 /*DWMWA_WINDOW_CORNER_PREFERENCE*/, &corner, sizeof corner);
    COLORREF border = RGB(34, 41, 51); DwmSetWindowAttribute(g_wnd, 34 /*DWMWA_BORDER_COLOR*/, &border, sizeof border);
    ShowWindow(g_wnd, show == SW_HIDE ? SW_SHOWNORMAL : show);
    UpdateWindow(g_wnd);
    SetForegroundWindow(g_wnd);

    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    GdiplusShutdown(tok);
    if (mtx) CloseHandle(mtx);
    return 0;
}
