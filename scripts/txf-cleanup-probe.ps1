param([string]$CrashFixture)

# Research probe only. This is not part of application cleanup and never opens a GUI.
# Every filesystem mutation is confined to its unique disposable fixture directory.
# The tests establish behavior on this local NTFS host, not Dropbox, UNC, EFS,
# ReFS, hardware power-loss recovery, or normal Windows Recycle Bin restoration.
# TxF is discouraged for new dependencies and may disappear in future Windows.
# A successful result does not enable application deletion. In particular, the
# probe does not prove that an ordinary local NTFS path is outside legacy sync
# folders: CFAPI/SyncRootManager describe registered roots, not arbitrary sync
# programs. Reparse/placeholder attributes and a negative CFAPI response alone
# are therefore insufficient evidence for a strict non-cloud eligibility rule.
# The source guard used by the application also cannot overlap the tested TxF
# lock on this host. Any future implementation must rehash all bytes and check
# identity after the necessary guard release; stamps alone cannot bridge it.
# API contracts used by the probe:
# https://learn.microsoft.com/en-us/windows/win32/fileio/programming-considerations-for-transacted-fileio-
# https://learn.microsoft.com/en-us/windows/win32/api/ktmw32/nf-ktmw32-createtransaction
# https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle
# https://learn.microsoft.com/en-us/windows/win32/fileio/deprecation-of-txf
# https://learn.microsoft.com/en-us/windows/win32/api/cfapi/nf-cfapi-cfgetsyncrootinfobypath
# https://learn.microsoft.com/en-us/uwp/api/windows.storage.provider.storageprovidersyncrootmanager.getcurrentsyncroots
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
if ($CrashFixture) {
    $resolvedCrashFixture = [IO.Path]::GetFullPath($CrashFixture)
    if ([IO.Path]::GetDirectoryName($resolvedCrashFixture) -ne $PSScriptRoot -or [IO.Path]::GetFileName($resolvedCrashFixture) -notmatch '^\.txf-probe-fixtures-[0-9a-f]{32}$' -or !(Test-Path -LiteralPath $resolvedCrashFixture -PathType Container)) {
        throw 'Crash probe requires an existing disposable fixture directly under this scripts folder.'
    }
}
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using Microsoft.Win32.SafeHandles;

public static class TxfCleanupProbe {
    const uint READ = 0x80000000, WRITE_ATTRIBUTES = 0x100, DELETE = 0x10000;
    const uint SHARE = 7, OPEN_EXISTING = 3, CREATE_NEW = 1;
    [DllImport("ktmw32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateTransaction(IntPtr security, IntPtr uow, uint options, uint isolation, uint flags, uint timeout, string description);
    [DllImport("ktmw32.dll", SetLastError = true)] static extern bool CommitTransaction(IntPtr tx);
    [DllImport("ktmw32.dll", SetLastError = true)] static extern bool RollbackTransaction(IntPtr tx);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateFileTransactedW(string name, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template, IntPtr tx, IntPtr mini, IntPtr extended);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateFileW(string name, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetFileInformationByHandle(IntPtr handle, uint kind, byte[] data, uint length);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetFileInformationByHandle(IntPtr handle, out FileInfo info);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr FindFirstStreamTransactedW(string name, uint level, out StreamInfo data, uint flags, IntPtr tx);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool FindNextStreamW(IntPtr search, out StreamInfo data);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool FindClose(IntPtr search);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateHardLinkW(string link, string original, IntPtr security);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileMappingW(IntPtr file, IntPtr security, uint protect, uint high, uint low, string name);
    [StructLayout(LayoutKind.Sequential)] struct FileInfo {
        public uint attributes, createLow, createHigh, accessLow, accessHigh, writeLow, writeHigh, volume, sizeHigh, sizeLow, links, indexHigh, indexLow;
    }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct StreamInfo {
        public long size;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 296)] public string name;
    }
    static void Require(bool condition, string text) { if (!condition) throw new Exception(text); }
    static IntPtr Checked(IntPtr handle, string text) { if (handle == new IntPtr(-1)) { int code = Marshal.GetLastWin32Error(); throw new Win32Exception(code, text + " (Win32=" + code + ")"); } return handle; }
    static void WriteText(string path, string text) {
        IntPtr raw = Checked(CreateFileW(path, 0x40000000, SHARE, IntPtr.Zero, CREATE_NEW, 0, IntPtr.Zero), "Create fixture file");
        using (SafeFileHandle handle = new SafeFileHandle(raw, true))
        using (FileStream stream = new FileStream(handle, FileAccess.Write))
        using (StreamWriter writer = new StreamWriter(stream)) { writer.Write(text); }
    }
    public static string ReadText(string path) {
        IntPtr raw = Checked(CreateFileW(path, READ, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero), "Read fixture file");
        using (SafeFileHandle handle = new SafeFileHandle(raw, true))
        using (FileStream stream = new FileStream(handle, FileAccess.Read))
        using (StreamReader reader = new StreamReader(stream)) { return reader.ReadToEnd(); }
    }
    static IntPtr Tx() { return Checked(CreateTransaction(IntPtr.Zero, IntPtr.Zero, 0, 0, 0, 0, "Disposable Zip Batch Compress safety probe"), "CreateTransaction"); }
    static IntPtr Open(string path, IntPtr tx) { return Checked(CreateFileTransactedW(path, READ | WRITE_ATTRIBUTES | DELETE, SHARE, IntPtr.Zero, OPEN_EXISTING, 0x00200000, IntPtr.Zero, tx, IntPtr.Zero, IntPtr.Zero), "CreateFileTransactedW"); }
    static IntPtr OpenDirectory(string path, IntPtr tx) { return Checked(CreateFileTransactedW(path, 0x80 | WRITE_ATTRIBUTES | DELETE | 6, SHARE, IntPtr.Zero, OPEN_EXISTING, 0x02200000, IntPtr.Zero, tx, IntPtr.Zero, IntPtr.Zero), "CreateFileTransactedW directory"); }
    static void Mark(IntPtr file) { Require(SetFileInformationByHandle(file, 4, new byte[] { 1 }, 1), "FileDispositionInfo: " + Marshal.GetLastWin32Error()); }
    static void WriterDenied(string path, bool create) {
        IntPtr other = CreateFileW(path, 0x40000000, SHARE, IntPtr.Zero, create ? CREATE_NEW : OPEN_EXISTING, 0, IntPtr.Zero);
        int code = Marshal.GetLastWin32Error();
        if (other != new IntPtr(-1)) { CloseHandle(other); throw new Exception("Unsafe: outside writer opened " + path); }
        Require(code == 32 || code == 6800, "Unexpected outside-writer error: " + code);
    }
    static void OpenDenied(IntPtr candidate, string reason) {
        int code = Marshal.GetLastWin32Error();
        if (candidate != new IntPtr(-1)) { CloseHandle(candidate); throw new Exception("Unsafe: transacted lock coexists with " + reason); }
        Require(code == 32 || code == 6800 || code == 1224, "Unexpected lock-conflict error " + code + " for " + reason);
    }
    static string Streams(string path, IntPtr tx) {
        StreamInfo data;
        IntPtr search = Checked(FindFirstStreamTransactedW(path, 0, out data, 0, tx), "FindFirstStreamTransactedW");
        StringBuilder names = new StringBuilder();
        try {
            do { names.AppendLine(data.name); } while (FindNextStreamW(search, out data));
            Require(Marshal.GetLastWin32Error() == 38, "Stream enumeration did not reach EOF.");
        } finally { FindClose(search); }
        return names.ToString();
    }
    static byte[] Hash(IntPtr file) {
        using (SafeFileHandle handle = new SafeFileHandle(file, false))
        using (FileStream stream = new FileStream(handle, FileAccess.Read))
        using (SHA256 sha = SHA256.Create()) { return sha.ComputeHash(stream); }
    }
    static bool SameHash(byte[] left, byte[] right) {
        if (left.Length != right.Length) return false;
        for (int i = 0; i < left.Length; i++) if (left[i] != right[i]) return false;
        return true;
    }
    public static void HandoffProbe(string directory) {
        string path = Path.Combine(directory, "source-guard-handoff.txt");
        WriteText(path, "verified bytes before lock transfer");
        // Match the application's cleanup guard: default-stream read plus
        // DELETE, sharing reads and deletes but never default-stream writes.
        IntPtr guard = Checked(CreateFileW(path, READ | DELETE, 5, IntPtr.Zero, OPEN_EXISTING, 0x00200000, IntPtr.Zero), "Open application-style source guard");
        byte[] expected;
        IntPtr tx = IntPtr.Zero, file = IntPtr.Zero;
        try {
            expected = Hash(guard); tx = Tx();
            file = CreateFileTransactedW(path, READ | WRITE_ATTRIBUTES | DELETE, SHARE, IntPtr.Zero, OPEN_EXISTING, 0x00200000, IntPtr.Zero, tx, IntPtr.Zero, IntPtr.Zero);
            if (file == new IntPtr(-1)) {
                int code = Marshal.GetLastWin32Error(); file = IntPtr.Zero;
                Require(code == 32 || code == 6800, "Unexpected guarded transfer error: " + code);
                Console.WriteLine("OBSERVED: direct application-style source guard to TxF transfer is denied, Win32=" + code + "; a full rehash after releasing that guard is required");
            }
            CloseHandle(guard); guard = IntPtr.Zero;
            if (file == IntPtr.Zero) file = Open(path, tx);
            Require(SameHash(expected, Hash(file)), "Complete source SHA-256 changed during guarded handoff");
            WriterDenied(path, false);
            WriterDenied(path + ":late-after-handoff", true);
            Require(Streams(path, tx).Trim() == "::$DATA", "Unexpected stream after guarded handoff");
            Mark(file); CloseHandle(file); file = IntPtr.Zero;
            Require(CommitTransaction(tx), "Guarded source handoff commit failed: " + Marshal.GetLastWin32Error());
        } finally { if (file != IntPtr.Zero) CloseHandle(file); if (guard != IntPtr.Zero) CloseHandle(guard); if (tx != IntPtr.Zero) { RollbackTransaction(tx); CloseHandle(tx); } }
        Require(!File.Exists(path), "Guarded source handoff did not delete the disposable file");
        Console.WriteLine("PASS: complete source SHA-256 is checked under TxF after guard handoff, before commit");

        path = Path.Combine(directory, "handoff-content-change.txt");
        WriteText(path, "original verified content");
        guard = Checked(CreateFileW(path, READ, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero), "Open original hash reader");
        FileInfo expectedInfo;
        try {
            Require(GetFileInformationByHandle(guard, out expectedInfo), "Read original source identity and metadata");
            expected = Hash(guard);
        } finally { CloseHandle(guard); guard = IntPtr.Zero; }
        // A transfer implemented by dropping the old guard first must never
        // trust preserved identity, length, or timestamps without a full hash.
        DateTime originalCreated = File.GetCreationTimeUtc(path), originalWritten = File.GetLastWriteTimeUtc(path);
        File.WriteAllText(path, "modified verified content");
        File.SetCreationTimeUtc(path, originalCreated); File.SetLastWriteTimeUtc(path, originalWritten);
        tx = Tx(); file = IntPtr.Zero;
        try {
            file = Open(path, tx);
            FileInfo actualInfo;
            Require(GetFileInformationByHandle(file, out actualInfo), "Read changed source identity and metadata");
            Require(expectedInfo.volume == actualInfo.volume && expectedInfo.indexHigh == actualInfo.indexHigh && expectedInfo.indexLow == actualInfo.indexLow &&
                expectedInfo.sizeHigh == actualInfo.sizeHigh && expectedInfo.sizeLow == actualInfo.sizeLow &&
                expectedInfo.createHigh == actualInfo.createHigh && expectedInfo.createLow == actualInfo.createLow &&
                expectedInfo.writeHigh == actualInfo.writeHigh && expectedInfo.writeLow == actualInfo.writeLow,
                "Changed-byte fixture did not preserve source identity, length, and timestamps");
            Require(!SameHash(expected, Hash(file)), "Complete hash missed changed source bytes");
        } finally { if (file != IntPtr.Zero) CloseHandle(file); RollbackTransaction(tx); CloseHandle(tx); }
        Require(ReadText(path) == "modified verified content", "Rejected source bytes were not retained");
        Console.WriteLine("PASS: complete rehash rejects changed bytes after a source-lock gap and rollback retains the modified original");
    }
    public static void ReaderProbe(string directory) {
        string path = Path.Combine(directory, "outside-reader.txt");
        WriteText(path, "disposable content with another reader");
        IntPtr reader = Checked(CreateFileW(path, READ, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero), "Open outside reader");
        IntPtr tx = IntPtr.Zero, file = IntPtr.Zero;
        bool recreated = false;
        try {
            tx = Tx();
            file = Open(path, tx); Mark(file); CloseHandle(file); file = IntPtr.Zero;
            bool committed = CommitTransaction(tx);
            int code = Marshal.GetLastWin32Error();
            Console.WriteLine("OBSERVED: commit with an outside read handle returned " + committed + ", Win32=" + code + ", original path exists=" + File.Exists(path));
            if (committed) {
                Require(!File.Exists(path), "Commit succeeded but the source name remains; outcome requires manual review");
                // Once commit removes the original name, another process is
                // allowed to create a different file there. Closing an old
                // reader must not delete the newly created replacement/ADS.
                WriteText(path + ":late-after-reader-commit", "new post-commit file must survive");
                recreated = true;
            }
        } finally { if (file != IntPtr.Zero) CloseHandle(file); CloseHandle(reader); if (tx != IntPtr.Zero) { RollbackTransaction(tx); CloseHandle(tx); } }
        if (recreated) {
            Require(ReadText(path + ":late-after-reader-commit") == "new post-commit file must survive", "A new post-commit file was lost when an outside reader closed");
            Console.WriteLine("PASS: successful commit unlinks the original despite an outside reader, and later-created file/ADS survives that reader closing");
        } else {
            Require(ReadText(path) == "disposable content with another reader", "Failed commit lost the original");
            Console.WriteLine("PASS: failed commit retains the source with an outside reader");
        }
    }
    public static void MainProbe(string directory) {
        string path = Path.Combine(directory, "lock-and-commit.txt");
        WriteText(path, "verified default stream");
        WriteText(path + ":existing", "unarchived stream must survive rollback");
        IntPtr tx = Tx(), file = IntPtr.Zero;
        try {
            file = Open(path, tx);
            FileInfo before, during;
            Require(GetFileInformationByHandle(file, out before), "Read identity");
            WriterDenied(path, false);
            WriterDenied(path + ":existing", false);
            WriterDenied(path + ":future", true);
            Require(Streams(path, tx).Contains(":existing:$DATA"), "Existing ADS was missed");
            Require(GetFileInformationByHandle(file, out during), "Read identity twice");
            Require(before.volume == during.volume && before.indexHigh == during.indexHigh && before.indexLow == during.indexLow, "Identity changed");
            Console.WriteLine("PASS: transaction lock blocks default, existing ADS, and future ADS writers before validation");
            Mark(file);
            CloseHandle(file); file = IntPtr.Zero;
            WriterDenied(path + ":future-before-commit", true);
            Require(File.Exists(path), "Staged delete escaped transaction before commit");
            Require(RollbackTransaction(tx), "Rollback failed");
        } finally { if (file != IntPtr.Zero) CloseHandle(file); RollbackTransaction(tx); CloseHandle(tx); }
        Require(ReadText(path) == "verified default stream", "Rollback lost default content");
        Require(ReadText(path + ":existing") == "unarchived stream must survive rollback", "Rollback lost ADS");
        Console.WriteLine("PASS: rollback after closing delete-pending handle retains default content and ADS");

        string commitPath = Path.Combine(directory, "commit.txt");
        WriteText(commitPath, "disposable verified content");
        tx = Tx(); file = IntPtr.Zero;
        try {
            file = Open(commitPath, tx);
            Require(!Streams(commitPath, tx).Contains(":existing"), "Unexpected stream");
            Mark(file); CloseHandle(file); file = IntPtr.Zero;
            WriterDenied(commitPath + ":future-before-commit", true);
            Require(File.Exists(commitPath), "Staged delete escaped before commit");
            Require(CommitTransaction(tx), "Commit failed: " + Marshal.GetLastWin32Error());
        } finally { if (file != IntPtr.Zero) CloseHandle(file); RollbackTransaction(tx); CloseHandle(tx); }
        Require(!File.Exists(commitPath), "Commit did not delete disposable file");
        Console.WriteLine("PASS: transaction lock persists after final source handle closes until atomic commit");

        string conflicts = Path.Combine(directory, "conflicts.txt");
        string alias = Path.Combine(directory, "hard-link.txt");
        WriteText(conflicts, "existing mapped/writer content");
        WriteText(conflicts + ":existing", "existing alternate stream");
        Require(CreateHardLinkW(alias, conflicts, IntPtr.Zero), "Create disposable hard link");
        tx = Tx(); file = IntPtr.Zero;
        try {
            file = Open(conflicts, tx);
            WriterDenied(alias + ":new-through-hardlink", true);
            WriterDenied(alias + ":existing", false);
        } finally { if (file != IntPtr.Zero) CloseHandle(file); RollbackTransaction(tx); CloseHandle(tx); }
        Console.WriteLine("PASS: transaction locks cover stream access through another hard-link path");

        foreach (string suffix in new string[] { "", ":existing" }) {
            IntPtr writer = Checked(CreateFileW(conflicts + suffix, 0xc0000000, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero), "Open preexisting writer");
            tx = Tx();
            try { OpenDenied(CreateFileTransactedW(conflicts, READ | WRITE_ATTRIBUTES | DELETE, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero, tx, IntPtr.Zero, IntPtr.Zero), "an existing outside writer on " + suffix); }
            finally { CloseHandle(writer); RollbackTransaction(tx); CloseHandle(tx); }

            writer = Checked(CreateFileW(conflicts + suffix, 0xc0000000, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero), "Open map writer");
            IntPtr mapping = CreateFileMappingW(writer, IntPtr.Zero, 4, 0, 0, null);
            Require(mapping != IntPtr.Zero, "Create writable mapping");
            CloseHandle(writer);
            tx = Tx();
            try { OpenDenied(CreateFileTransactedW(conflicts, READ | WRITE_ATTRIBUTES | DELETE, SHARE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero, tx, IntPtr.Zero, IntPtr.Zero), "a live writable mapping on " + suffix); }
            finally { CloseHandle(mapping); RollbackTransaction(tx); CloseHandle(tx); }
        }
        Console.WriteLine("PASS: transaction lock refuses preexisting writers and writable mappings in default and alternate streams");

        string folder = Path.Combine(directory, "directory-rollback");
        Directory.CreateDirectory(folder);
        string child = Path.Combine(folder, "child.txt");
        WriteText(child, "child retained on directory conflict");
        tx = Tx(); IntPtr parent = IntPtr.Zero; file = IntPtr.Zero;
        try {
            parent = OpenDirectory(folder, tx); file = Open(child, tx);
            WriterDenied(folder + ":new-unarchived-data", true);
            Mark(file); CloseHandle(file); file = IntPtr.Zero;
            // A transacted directory handle does not isolate directory membership.
            WriteText(Path.Combine(folder, "late-child.txt"), "must not be lost");
            Require(!SetFileInformationByHandle(parent, 4, new byte[] { 1 }, 1), "Unsafe: directory marked despite an unexpected child");
            Require(Marshal.GetLastWin32Error() == 145, "Expected ERROR_DIR_NOT_EMPTY");
        } finally { if (file != IntPtr.Zero) CloseHandle(file); if (parent != IntPtr.Zero) CloseHandle(parent); RollbackTransaction(tx); CloseHandle(tx); }
        Require(ReadText(child) == "child retained on directory conflict", "Rollback lost the staged child");
        Require(ReadText(Path.Combine(folder, "late-child.txt")) == "must not be lost", "Unexpected child was lost");
        Console.WriteLine("PASS: late directory children force rollback and retain both staged and unexpected content");

        folder = Path.Combine(directory, "directory-commit"); Directory.CreateDirectory(folder);
        child = Path.Combine(folder, "child.txt"); WriteText(child, "disposable");
        tx = Tx(); parent = IntPtr.Zero; file = IntPtr.Zero;
        try {
            parent = OpenDirectory(folder, tx); file = Open(child, tx);
            Mark(file); CloseHandle(file); file = IntPtr.Zero;
            Mark(parent); CloseHandle(parent); parent = IntPtr.Zero;
            WriterDenied(Path.Combine(folder, "late-child.txt"), true);
            WriterDenied(folder + ":late-ads", true);
            Require(Directory.Exists(folder), "Staged folder disappeared before commit");
            Require(CommitTransaction(tx), "Directory commit failed: " + Marshal.GetLastWin32Error());
        } finally { if (file != IntPtr.Zero) CloseHandle(file); if (parent != IntPtr.Zero) CloseHandle(parent); RollbackTransaction(tx); CloseHandle(tx); }
        Require(!Directory.Exists(folder), "Committed directory still exists");
        Console.WriteLine("PASS: staged directory deletion blocks new children and ADS through final commit");
    }
    public static void CrashProbe(string directory) {
        string path = Path.Combine(directory, "crash.txt");
        WriteText(path, "retain after killed process");
        WriteText(path + ":unknown", "retain ADS after killed process");
        IntPtr tx = Tx();
        IntPtr file = Open(path, tx);
        Mark(file); CloseHandle(file);
        WriterDenied(path + ":future", true);
        WriteText(Path.Combine(directory, "ready.txt"), "staged deletion and closed source handle");
        Thread.Sleep(30000);
        RollbackTransaction(tx); CloseHandle(tx);
        throw new Exception("Parent did not terminate the owned probe process.");
    }
}
'@

if ($CrashFixture) {
    [TxfCleanupProbe]::CrashProbe($CrashFixture)
    exit
}

$fixture = Join-Path $workspace ('scripts\.txf-probe-fixtures-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($fixture)
$child = $null
try {
    [TxfCleanupProbe]::MainProbe($fixture)
    [TxfCleanupProbe]::HandoffProbe($fixture)
    [TxfCleanupProbe]::ReaderProbe($fixture)
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("& '" + $PSCommandPath.Replace("'", "''") + "' -CrashFixture '" + $fixture.Replace("'", "''") + "'"))
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = (Get-Process -Id $PID).Path
    $start.Arguments = '-NoProfile -NonInteractive -EncodedCommand ' + $encoded
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $child = [Diagnostics.Process]::Start($start)
    $ready = Join-Path $fixture 'ready.txt'
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    while (!(Test-Path -LiteralPath $ready) -and !$child.HasExited -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Milliseconds 100
    }
    if (!(Test-Path -LiteralPath $ready)) { throw ('Child did not reach the crash checkpoint: ' + $child.StandardError.ReadToEnd()) }
    $child.Kill()
    if (!$child.WaitForExit(10000)) { throw 'Owned probe process did not terminate.' }
    if ([TxfCleanupProbe]::ReadText((Join-Path $fixture 'crash.txt')) -ne 'retain after killed process') { throw 'Crash rollback lost default content.' }
    if ([TxfCleanupProbe]::ReadText((Join-Path $fixture 'crash.txt:unknown')) -ne 'retain ADS after killed process') { throw 'Crash rollback lost ADS.' }
    Write-Output 'PASS: process termination after staged deletion restores original content and unknown ADS'
} finally {
    if ($child) { if (!$child.HasExited) { $child.Kill(); [void]$child.WaitForExit(10000) }; $child.Dispose() }
    $resolvedFixture = [IO.Path]::GetFullPath($fixture)
    $expectedParent = [IO.Path]::GetFullPath((Join-Path $workspace 'scripts'))
    if ([IO.Path]::GetDirectoryName($resolvedFixture) -ne $expectedParent -or [IO.Path]::GetFileName($resolvedFixture) -notlike '.txf-probe-fixtures-*') { throw 'Refusing fixture cleanup outside its verified workspace location.' }
    Remove-Item -LiteralPath $resolvedFixture -Recurse -Force
}
