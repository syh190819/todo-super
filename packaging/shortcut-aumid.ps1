# Shared helper: write/read PKEY_AppUserModel_ID on a TodoSuper .lnk.
# Windows only shows WinRT toast notifications for an unpackaged desktop app
# when a Start Menu shortcut carries the same AppUserModelID as the process.
# ASCII-only on purpose: Windows PowerShell 5.1 compatible.
if (-not ('TodoSuper.ShortcutAumid' -as [type])) {
  Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

namespace TodoSuper {
  [StructLayout(LayoutKind.Sequential, Pack = 4)]
  public struct PropertyKey {
    public Guid fmtid;
    public uint pid;
    public PropertyKey(Guid fmtid, uint pid) { this.fmtid = fmtid; this.pid = pid; }
  }

  // x64 PROPVARIANT: vt at offset 0, union at offset 8, total 24 bytes.
  [StructLayout(LayoutKind.Explicit, Size = 24)]
  public struct PropVariant {
    [FieldOffset(0)] public ushort vt;
    [FieldOffset(8)] public IntPtr ptr;
  }

  [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  internal interface IPropertyStore {
    void GetCount(out uint cProps);
    void GetAt(uint iProp, out PropertyKey pkey);
    void GetValue(ref PropertyKey key, out PropVariant pv);
    void SetValue(ref PropertyKey key, ref PropVariant pv);
    void Commit();
  }

  public static class ShortcutAumid {
    static readonly Guid PKEY_FMTID = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
    const uint PKEY_PID = 5;
    const uint GPS_READWRITE = 2;
    const ushort VT_LPWSTR = 31;

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
    static extern void SHGetPropertyStoreFromParsingName(string pszPath, IntPtr pbc, uint flags, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out IPropertyStore ppv);

    [DllImport("ole32.dll")]
    static extern int PropVariantClear(ref PropVariant pvar);

    static IPropertyStore Open(string lnk) {
      Guid iid = typeof(IPropertyStore).GUID;
      IPropertyStore store;
      SHGetPropertyStoreFromParsingName(lnk, IntPtr.Zero, GPS_READWRITE, ref iid, out store);
      return store;
    }

    public static void Set(string lnk, string appId) {
      IPropertyStore store = Open(lnk);
      PropertyKey key = new PropertyKey(PKEY_FMTID, PKEY_PID);
      PropVariant pv = new PropVariant();
      pv.vt = VT_LPWSTR;
      pv.ptr = Marshal.StringToCoTaskMemUni(appId);
      try {
        store.SetValue(ref key, ref pv);
        store.Commit();
      } finally {
        PropVariantClear(ref pv);
        Marshal.ReleaseComObject(store);
      }
    }

    public static string Get(string lnk) {
      IPropertyStore store = Open(lnk);
      PropertyKey key = new PropertyKey(PKEY_FMTID, PKEY_PID);
      PropVariant pv;
      try {
        store.GetValue(ref key, out pv);
        try {
          if (pv.vt != VT_LPWSTR || pv.ptr == IntPtr.Zero) { return null; }
          return Marshal.PtrToStringUni(pv.ptr);
        } finally {
          PropVariantClear(ref pv);
        }
      } finally {
        Marshal.ReleaseComObject(store);
      }
    }
  }
}
'@
}

function Set-ShortcutAppUserModelId {
  param(
    [Parameter(Mandatory = $true)][string]$Lnk,
    [Parameter(Mandatory = $true)][string]$AppUserModelId
  )
  [TodoSuper.ShortcutAumid]::Set($Lnk, $AppUserModelId)
}

function Get-ShortcutAppUserModelId {
  param([Parameter(Mandatory = $true)][string]$Lnk)
  return [TodoSuper.ShortcutAumid]::Get($Lnk)
}
