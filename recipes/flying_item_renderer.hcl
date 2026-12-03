entry "FlyingItemRenderer.flushTessellator" {
  kind     = "function"
  notes    = "void (MinecraftUIRenderContext* ui, BaseActorRenderContext* ctx, byte const* flags): the flush the flying-item draw runs after each ItemRenderer.renderGuiItemNew call. It returns at once unless the tessellator of the ScreenContext (ctx+28h, then +0B0h) has mTessellating (+2A0h) set, which a component tessellated block leaves set outside a shared mesh batch. Otherwise it builds the mesh `Untagged Tessellator Mesh` and sends it through the UI render graph with the `ui_item` material, the ItemRenderer textures (+110h, +120h) and the render layer flags from bits 0 to 3 of *flags (the byte of ItemRenderer.isComponentTessellatedItem); with the render graph off it draws at once. From ui it reads only the ScreenContext at +10h. The name is the loader's; the symbol is stripped. Its only callers are the two calls in the flying-item draw. Recipe 0 is the first call site, after the first draw: `mov rdx,r15; mov r8,rdi; mov r9d,ebx; call <renderGuiItemNew>; nop; lea rdx,[rbp+..]; lea r8,[rbp+..]; mov rcx,rsi; call`, read as the last call target. Recipe 1 is the second call site, after the glint draw: `mov byte ptr [rsp+..],..; lea rdx,[rbp+..]; mov r8,rdi; mov r9d,ebx; call; nop; lea rdx,[rbp+..]; lea r8,[rbp+..]; mov rcx,rsi; call`, read the same way. Every displacement, immediate and branch byte is a wildcard. Check function_start. Value 4C95330h on 6afa31ec-6f4b2f38c1f772e3 (1.26.65.01)."

  recipe {
    step "pattern" {
      bytes  = "4C 89 FA 49 89 F8 41 89 D9 E8 ?? ?? ?? ?? 90 48 8D 55 ?? 4C 8D 85 ?? ?? ?? ?? 48 89 F1 E8 ?? ?? ?? ??"
      offset = 29
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "C6 44 24 ?? ?? 48 8D 55 ?? 49 89 F8 41 89 D9 E8 ?? ?? ?? ?? 90 48 8D 55 ?? 4C 8D 85 ?? ?? ?? ?? 48 89 F1 E8 ?? ?? ?? ??"
      offset = 35
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}
