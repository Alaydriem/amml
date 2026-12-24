entry "ComponentRenderBatch.mComponents" {
  kind     = "field"
  notes    = "Offset in ComponentRenderBatch of the std::vector of the custom render components the batch draws (pointers): B8h on 1.26.70.03 and 1.26.71.01; the end pointer follows at +8. A batch is the unit of one shared mesh of the UI. Recipe 0 is the draw loop of the batch in the screen view renderer: begin and end are loaded and for each component slot 29 of the MinecraftUIRenderContext is called with the component and the pass of the batch. Recipe 1 is in MinecraftUIRenderContext::endSharedMeshBatch (slot 12): for a batch with the custom setup flag the first component is read and its renderer is called."

  recipe {
    step "pattern" {
      bytes  = "48 8B B3 ?? ?? ?? ?? 48 8B BB ?? ?? ?? ?? 48 39 FE 74 ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? 48 8B 16 44 8B 83 ?? ?? ?? ?? 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15"
      offset = 0
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "80 BA ?? ?? ?? ?? ?? 75 ?? 48 8B 82 ?? ?? ?? ?? 48 3B 82 ?? ?? ?? ?? 74 ?? 48 8B 00 4C 8B 40"
      offset = 9
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 256
  }
}
