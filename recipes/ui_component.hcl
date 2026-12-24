entry "UIComponent.mOwner" {
  kind     = "field"
  notes    = "Offset in UIComponent of mOwner, the UIControl* the component belongs to (a raw pointer, right after the vtable): 8 on 1.26.70.03 and 1.26.71.01. Recipe 0 is slot 29 of the MinecraftUIRenderContext, which draws one custom render component: the renderer of the component is loaded into rcx and tested, the client of the context into r10, the owner into r9, then the draw slot of the renderer is called with (context, client, owner, pass). Recipe 1 is the setup of a custom render component before its draw: the alpha goes to the renderer, then the renderer is called with (client, owner)."

  recipe {
    step "pattern" {
      bytes  = "48 83 EC ?? 49 89 CB 48 8B 4A ?? 48 85 C9 74 ?? 4D 8B 53 ?? 4C 8B 4A ?? 48 8B 01 48 8B 40 ?? 44 89 44 24 ?? 4C 89 DA 4D 89 D0"
      offset = 20
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "F3 0F 11 40 ?? 4C 8B 41 ?? 48 8B 49 ?? 48 8B 01 48 8B 40 ?? 49 89 D7 FF 15"
      offset = 5
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 8
    max = 32
  }
}
