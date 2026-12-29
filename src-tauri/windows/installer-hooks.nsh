; NSIS installer hooks for the Windows build (Tauri v2 `bundle.windows.nsis.installerHooks`).
;
; Device sync needs inbound traffic to the app: the HTTPS sync server (default TCP
; 42719, falling back to a free port when it is taken) and mDNS discovery on UDP
; 5353. Without a rule Windows shows a firewall prompt on first start; answering it
; only "Public" leaves sync blocked on private/domain networks, and a machine with
; no interactive desktop never gets a rule at all.
;
; The rule is program based, which is exactly what the Windows prompt itself grants
; and what keeps the port fallback working. It is created for every profile.

!macro IT_FIREWALL_REMOVE
  ; Exit code 1 just means "no rule matched" (normal on a first install), so this
  ; one stays silent; a genuinely failed *creation* is reported in POSTINSTALL.
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="${PRODUCTNAME}"'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Allowing ${PRODUCTNAME} through the Windows firewall (device sync)"
  ; Remove first so an upgrade or reinstall stays idempotent.
  !insertmacro IT_FIREWALL_REMOVE
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="${PRODUCTNAME}" dir=in action=allow profile=any program="$INSTDIR\${MAINBINARYNAME}.exe"'
  Pop $0
  ; Without the rule device sync still needs the runtime firewall prompt, so say so
  ; instead of failing silently.
  ${If} $0 != 0
    DetailPrint "Warning: the ${PRODUCTNAME} firewall rule could not be created (netsh exit code $0). Device sync may require the Windows firewall prompt."
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro IT_FIREWALL_REMOVE
!macroend