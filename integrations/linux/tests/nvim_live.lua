-- Executed by test_install.py inside a real, isolated Neovim.
local api = vim.api
local note = vim.b.orthos_note
local before = vim.env.ORTHOS_TEST_BEFORE or "🚀 я незнаю"
local suggestion = vim.env.ORTHOS_TEST_SUGGESTION or "не знаю"
-- Corrections can target a phrase in the middle of a line. Neovim extmarks
-- use byte offsets (including after emoji); Lua's string.find does too.
local wrong = vim.env.ORTHOS_TEST_WRONG or assert(before:match("[^ ]+$"))
local first, last = before:find(wrong, 1, true)
assert(first, "missing test span")
local prefix = before:sub(1, first - 1)
local after = prefix .. suggestion .. before:sub(last + 1)
local selected = false
local function assert_ui()
  assert(vim.g.loaded_orthos, "package not loaded")
  assert(vim.bo.filetype == "text", "expected text, got " .. vim.bo.filetype)
  assert(not vim.diagnostic.config().update_in_insert, "global settings changed")
  if note then
    assert(not vim.bo.swapfile and not vim.bo.modeline and not vim.bo.undofile)
    assert(vim.fn.filereadable(vim.env.CLIP_OUT) == 0, "automatic clipboard write")
  else
    api.nvim_input("i" .. before)
  end
end

local function underline()
  for _, mark in ipairs(api.nvim_buf_get_extmarks(0, -1, 0, -1, { details = true })) do
    local details = mark[4]
    if mark[2] == 0 and mark[3] == #prefix and details.end_col == last
      and tostring(details.hl_group):match("DiagnosticUnderline") then
      return true
    end
  end
end

-- Act like a user who selects one entry from the native code-action menu.
vim.ui.select = function(entries, opts, choose)
  assert(not selected and opts.kind == "codeaction" and #entries == 1)
  local title = opts.format_item(entries[1])
  assert(title:find(suggestion, 1, true), title)
  selected = true
  choose(entries[1], 1)
end

local step = 0
local function tick()
  if step == 0 then
    assert_ui()
    step = 1
  elseif step == 1 and underline() then
    assert(vim.fn.mode() == "i", "underline arrived only after leaving Insert")
    assert(api.nvim_get_current_line() == before, "unexpected automatic replacement")
    assert(#vim.diagnostic.get(0, { lnum = 0 }) == 1, "unexpected formatting complaints")
    api.nvim_input("<Esc>")
    step = 2
  elseif step == 2 and vim.fn.mode() == "n" then
    api.nvim_win_set_cursor(0, { 1, #prefix })
    api.nvim_input(note and "<F3>" or "gra")
    step = 3
  elseif step == 3 and selected and api.nvim_get_current_line() == after
      and #vim.diagnostic.get(0, { lnum = 0 }) == 0 and not underline() then
    if note then
      api.nvim_input("<F4>")
    else
      vim.cmd("OrthosDisable")
      assert(#vim.lsp.get_clients({ name = "orthos", bufnr = 0 }) == 0)
      vim.cmd("OrthosEnable")
      api.nvim_buf_set_lines(0, 0, -1, false, { before })
    end
    step = 4
  elseif step == 4 then
    if note then
      if vim.fn.filereadable(vim.env.CLIP_OUT) ~= 1 then return end
    else
      if not underline() then return end
      vim.bo.filetype = "lua"
      assert(#vim.lsp.get_clients({ name = "orthos", bufnr = 0 }) == 0 and not underline())
    end
    print("ORTHOS_LIVE_OK")
    vim.cmd("qa!")
  end
end

local rounds = 0
local function check()
  rounds = rounds + 1
  local ok, failure = xpcall(tick, debug.traceback)
  if not ok or rounds > 300 then
    print(failure or ("timeout in phase " .. step .. ": " .. vim.inspect(vim.diagnostic.get(0))))
    vim.cmd("cquit")
  end
  vim.defer_fn(check, 30)
end
vim.defer_fn(check, 30)
