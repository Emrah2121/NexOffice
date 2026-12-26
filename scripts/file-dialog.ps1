# Types a path into the Windows "Save as" or "Open" dialog of a program and confirms it.
param([Parameter(Mandatory)][int]$Root, [Parameter(Mandatory)][string]$Path)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class FileDialog {
    delegate bool Visit(IntPtr window, IntPtr data);
    [DllImport("user32")] static extern bool EnumWindows(Visit visit, IntPtr data);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr parent, Visit visit, IntPtr data);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out int process);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    static string Class(IntPtr window) { var name = new StringBuilder(64); GetClassName(window, name, 64); return name.ToString(); }
    static IntPtr Child(IntPtr parent, string type, params int[] ids) {
        var found = IntPtr.Zero;
        EnumChildWindows(parent, (w, _) => {
            if (Class(w) != type || Array.IndexOf(ids, GetDlgCtrlID(w)) < 0) return true;
            found = w; return false;
        }, IntPtr.Zero);
        return found;
    }
    public static bool Fill(int process, string path) {
        var done = false;
        EnumWindows((w, _) => {
            int owner; GetWindowThreadProcessId(w, out owner);
            if (owner != process || !IsWindowVisible(w) || Class(w) != "#32770") return true;
            var edit = Child(w, "Edit", 1001, 1148);
            var button = Child(w, "Button", 1);
            if (edit == IntPtr.Zero || button == IntPtr.Zero) return true;
            System.Threading.Thread.Sleep(500);
            // The dialog notices typed characters, not text that is set.
            SendMessage(edit, 0x00B1, IntPtr.Zero, (IntPtr)(-1));  // EM_SETSEL
            foreach (var letter in path) SendMessage(edit, 0x0102, (IntPtr)letter, IntPtr.Zero); // WM_CHAR
            PostMessage(button, 0x00F5, IntPtr.Zero, IntPtr.Zero); // BM_CLICK
            done = true; return false;
        }, IntPtr.Zero);
        return done;
    }
}
'@
for ($i = 0; $i -lt 80; $i++) {
    if ([FileDialog]::Fill($Root, $Path)) { exit 0 }
    Start-Sleep -Milliseconds 100
}
throw 'No file dialog appeared.'
