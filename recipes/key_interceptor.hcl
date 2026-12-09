entry "KeyInterceptor.filterKey" {
  kind   = "function"
  hooked = true
  notes  = "bool filterKey(int key, bool down), this report's name (the exe has no symbol): the game key interceptor that the window key-message handler asks first for every key message. ecx is the key (the low byte of wParam, zero-extended by the caller), dl is down ((message & ~4) == WM_KEYDOWN; the caller does not set the upper bits of rdx), al is the answer: non-zero means the game's interceptor took the key, and the handler then goes straight to its exit (`mov byte ptr [out+8],0`; return out) without the text-input steps and the key table. It locks a global, tests a registered interceptor object and calls it; r8 and r9 are written before use, and no stack argument is read. Its only caller is the key-message handler, on 1.26.65.1 and on 1.26.70.3; the same function and meaning on both, so no layout gate. The loader hooks it for the `key_filter` shape of input.key (1.26.70.3): it calls the original first and raises a key only when the game did not take it, the same order as the HIDControllerGameCoreDesktop.onKeyDown/onKeyUp hooks of 1.26.65.1, which the handler calls after this function. Recipe 0 is the head of the body (`push rbp; push r14; push rsi; push rdi; push rbx; sub rsp,..; lea rbp,[rsp+..]; mov qword ptr [rbp+..],-2; mov ebx,edx; mov esi,ecx; lea r14,[rip+..]; mov rcx,r14; call`), drafted from the 1.26.65.1 function; it matches once on each build, at the function start. Recipe 1 is the call in the key-message handler (`and eax,imm8; cmp eax,imm32; sete dl; movzx ecx,byte ptr [r8+..]; call`), read as the branch target; the handler holds the only WM_KEYDOWN test of each build. The two anchors are in two functions. Every immediate, displacement and branch byte is a wildcard. Evidence from 1.26.65.1: (1) the handler's message test and call, drafted from the 1.26.65.1 handler (the only function that tests WM_KEYDOWN/WM_SYSKEYDOWN, and the only path to HIDControllerGameCoreDesktop.onKeyDown/onKeyUp through their vtable slots), matches once on 1.26.70.3, in the new handler, and its call target is this function; (2) the 1.26.65.1 interceptor's head matches once on 1.26.70.3, in the same function. Added in 6aff85c6-40f68c25bd19613b (1.26.70.3). What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): this entry is for the release code shape only (core.codeShape 0: 1.26.65.1 and 1.26.70.3). On 1.27.0.20 (the preview shape, core.codeShape 1) the interceptor is inlined into the key-message handler: the handler runs the same lock, the `cmp byte ptr [rax],1`, the loads through `[rax+20h]` and `[rax+388h]` and the virtual calls at `[vtable+8]` and `[vtable+68h]` itself, so neither recipe finds a function and the entry is not for this build (the check entry_is core.codeShape = 0 says so; the recipes are unchanged). Evidence from 1.26.70.3: (1) the handler of 1.26.70.3 has one call to this function, after `(message & ~4) == 100h` into dl and the key byte into ecx, and the function body has those loads and calls; the handler of 1.27.0.20 has no call there and holds the same sequence inline; (2) the head pattern and the call-site pattern both have no match on 1.27.0.20. A mod that needs the key on the preview shape hooks KeyboardEventProcessor.feedKeyState. Class: real code change (inlined in the preview shape)."

  recipe {
    step "pattern" {
      bytes = "55 41 56 56 57 53 48 83 EC ?? 48 8D 6C 24 ?? 48 C7 45 ?? ?? ?? ?? ?? 89 D3 89 CE 4C 8D 35 ?? ?? ?? ?? 4C 89 F1 E8"
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes  = "83 E0 ?? 3D ?? ?? ?? ?? 0F 94 C2 41 0F B6 48 ?? E8"
      offset = 16
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}

  check "entry_is" {
    entry = "core.codeShape"
    value = 0
  }
}
