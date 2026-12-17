-- Standalone, disposable buffer for clients that cannot host a language server.
local api = vim.api
local function clipboard(command, options)
  if vim.fn.executable(command[1]) == 0 then
    vim.notify("Для буфера Wayland нужен пакет wl-clipboard.", vim.log.levels.ERROR)
    return
  end
  local result = vim.system(command, options):wait(3000)
  if result.code ~= 0 then
    vim.notify("Не удалось обратиться к буферу Wayland: " .. command[1], vim.log.levels.ERROR)
    return
  end
  return result
end

local profile = vim.env.ORTHOS_NOTE_PROFILE
if profile and profile ~= "" then vim.g.orthos_profile = profile end
dofile(vim.env.ORTHOS_NOTE_HOME .. "/orthos.lua")
if not vim.g.loaded_orthos then return end
vim.b.orthos_note = true
vim.bo.buftype = "nofile"
vim.bo.bufhidden = "wipe"
vim.bo.swapfile = false
api.nvim_buf_set_name(0, "orthos://note.txt")
vim.wo.linebreak = true
vim.wo.wrap = true
vim.wo.statusline = " Orthos   F2 Объяснить   F3 Заменить   F4 Копировать   Esc :q Закрыть %=%l:%c "

if vim.env.ORTHOS_READ_CLIPBOARD == "yes" then
  local paste = clipboard({ "wl-paste", "--no-newline", "--type", "text" }, {})
  if paste then
    local text = paste.stdout
    if #text > 262144 or text:find("\0", 1, true) then
      vim.notify("Нужен обычный текст не более 256 КиБ.", vim.log.levels.WARN)
    else
      api.nvim_buf_set_lines(0, 0, -1, false, vim.split(text, "\n", { plain = true }))
    end
  end
end

vim.bo.filetype = "text"
api.nvim_buf_create_user_command(0, "OrthosCopy", function()
  local text = table.concat(api.nvim_buf_get_lines(0, 0, -1, false), "\n")
  if text == "" then
    vim.notify("Пустая заметка. Буфер обмена не изменён.")
    return
  end
  local copy = clipboard({ "wl-copy", "--type", "text/plain;charset=utf-8" }, { stdin = text, stdout = false, stderr = false })
  if copy then vim.notify("Текст скопирован.") end
end, { desc = "Скопировать весь текст в буфер Wayland" })
vim.keymap.set({ "i", "n" }, "<F2>", "<Cmd>OrthosExplain<CR>", { buffer = true })
vim.keymap.set({ "i", "n" }, "<F3>", vim.lsp.buf.code_action, { buffer = true })
vim.keymap.set({ "i", "n" }, "<F4>", "<Cmd>OrthosCopy<CR>", { buffer = true })
vim.cmd("startinsert")
