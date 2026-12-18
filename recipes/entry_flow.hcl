entry "EntryFlow.versionPatch" {
  kind  = "field"
  notes = "Helper: the patch number of the second SemVersion that EntryFlow::evaluateOreUIEntryFlow builds and compares (1.26.70.3 on 26.70.3, 1.26.71.1 on 26.71): 46h on 26.70.3, 47h on 26.71. The function reads a different rollout on each build (26.70.3: an inline oreUiEntryFlow... text; 26.71: oreUiEntryFlowControlRolloutU7), and the forced start screen was tested only on 26.71, so EntryFlow.evaluateOreUIEntryFlow takes `entry_is EntryFlow.versionPatch = 0x47`. Recipe 0 finds the function by its option get (the pattern of EntryFlow.evaluateOreUIEntryFlow recipe 0, which matches once on both builds), goes to its start, then finds the two SemVersion builds in a row: `mov r9d,imm; call; nop; mov dword ptr [rsp+..],imm; mov dword ptr [rsp+..],imm; lea rcx,[rbp+disp]; mov edx,imm; mov r8d,imm; mov r9d,imm` and reads the immediate of the last `mov r9d` (the second version's patch). The pattern needs the first build before it, so it matches the second build only. Check: range 0..255."

  recipe {
    step "pattern" {
      bytes      = "41 B8 E9 02 ?? ?? FF 15 ?? ?? ?? ?? 90 48 83 BD ?? ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 8B 0F 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? FF 15"
      literal_ok = [
        "2: mov r8d,2E9h, the option id of oreui_entry_flow_last_known_state: the other option getters have the same code with other ids (26.70.3 and 26.71)",
        "3: the high byte of the option id 2E9h (26.70.3 and 26.71)",
      ]
    }
    step "function_start_of" {}
    step "pattern" {
      bytes  = "41 B9 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 C7 44 24 ?? ?? ?? ?? ?? C7 44 24 ?? ?? ?? ?? ?? 48 8D 4D ?? BA ?? ?? ?? ?? 41 B8 ?? ?? ?? ?? 41 B9"
      offset = 43
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 0
    max = 255
  }
}

entry "EntryFlow.evaluateOreUIEntryFlow" {
  kind   = "function"
  hooked = true
  notes  = "void EntryFlow::evaluateOreUIEntryFlow(std::shared_ptr<ConfigReader> config): 0x7506020 in 26.71. rcx = the EntryFlow, rdx = a pointer to the shared_ptr passed by value (the function releases it before it returns); it returns void. It runs on every boot before the start screen is chosen. It gets int option 2E9h (save tag oreui_entry_flow_last_known_state) from the options at this+8 (virtual at +0D8h), builds SemVersion 1.26.70 and 1.26.71, and, when a config reader is given, reads the bool client_features/oreUiEntryFlowControlRolloutU7 (by its text, loaded with movups, so string_xref cannot find it). The value is 1 (legacy start screen) or 1 + that bool (2: Ore UI). When the option is not locked (mImpl+238h is zero) it calls IntOption::set(option, value, true) once, at its end. Recipe 0 is the option get after the frame set-up: `mov r8d,2E9h; call [guard]; nop; cmp qword ptr [rbp+disp],0; je; mov rcx,[rdi]; mov rax,[rcx]; mov rax,[rax+disp]; lea rdx,[rbp+disp]; call [guard]`, then `function_start_of`. Recipe 1 is the call in its one-line caller (it moves the shared_ptr into a local and calls: `add rcx,8; movups xmm0,[rdx]; movaps [rsp+..],xmm0; xorps xmm0,xmm0; movups [rdx],xmm0; lea rdx,[rsp+..]; call`), read as a branch target. Both match once on 26.70.3 too (0x74e0f30), where the function reads another rollout; the forced start screen was tested only on 26.71, so the entry takes `entry_is EntryFlow.versionPatch = 0x47` and is not for 26.70.3. Check: function_start. Hooked by the loader for the start screen switch (with IntOption.set)."

  recipe {
    step "pattern" {
      bytes      = "41 B8 E9 02 ?? ?? FF 15 ?? ?? ?? ?? 90 48 83 BD ?? ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 8B 0F 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? FF 15"
      literal_ok = [
        "2: mov r8d,2E9h, the option id of oreui_entry_flow_last_known_state: the other option getters have the same code with other ids (26.70.3 and 26.71)",
        "3: the high byte of the option id 2E9h (26.70.3 and 26.71)",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes  = "48 83 C1 ?? 0F 10 02 0F 29 44 24 ?? 0F 57 C0 0F 11 02 48 8D 54 24 ?? E8"
      offset = 23
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}

  check "entry_is" {
    entry = "EntryFlow.versionPatch"
    value = 71
  }
}
