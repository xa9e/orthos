-- Loaded from a user package (opt in with install.py --neovim) or orthos-note.
if vim.g.loaded_orthos then return end
if vim.fn.has("nvim-0.11") ~= 1 then
  vim.notify("Для Orthos нужен Neovim 0.11 или новее.", vim.log.levels.ERROR)
  return
end
local api, lsp = vim.api, vim.lsp
local here = vim.fs.dirname(vim.fn.resolve(debug.getinfo(1, "S").source:sub(2)))
local filetypes = vim.g.orthos_filetypes or { "text", "markdown" }
-- Let the server choose its live profile unless set explicitly for documents.
local cmd = { here .. "/orthos-lsp.py", "--stdio" }
if vim.g.orthos_profile then
  if not vim.tbl_contains({ "chat", "default", "strict" }, vim.g.orthos_profile) then
    vim.notify("Orthos: укажите профиль chat, default или strict.", vim.log.levels.ERROR)
    return
  end
  vim.list_extend(cmd, { "--profile", vim.g.orthos_profile })
end

vim.g.loaded_orthos = true

local function attached(buf)
  local id = vim.b[buf].orthos_client_id
  if id and lsp.buf_is_attached(buf, id) then return id end
end

local function start(buf)
  if api.nvim_buf_get_name(buf) == "" then
    vim.notify("Orthos: задайте имя документа, например :file заметка.txt")
    return
  end
  if vim.bo[buf].buftype ~= "" and not vim.b[buf].orthos_note then return end
  if attached(buf) then return end
  vim.b[buf].orthos_client_id = lsp.start({
    name = "orthos",
    cmd = cmd,
    cmd_cwd = here,
    -- Neovim supports versioned edits but does not always advertise the field.
    capabilities = { workspace = { workspaceEdit = { documentChanges = true } } },
    -- Orthos reads only the open text. Share one worker across projects.
    flags = { debounce_text_changes = 60 },
    on_attach = function(client)
      -- Neovim normally waits for InsertLeave. Change only our push diagnostics.
      vim.diagnostic.config({
        update_in_insert = true,
        underline = true,
        signs = false,
        virtual_text = false,
        virtual_lines = false,
      }, lsp.diagnostic.get_namespace(client.id, false))
    end,
  }, { bufnr = buf })
end

local function detach(buf)
  local id = attached(buf)
  if id then
    lsp.buf_detach_client(buf, id)
    vim.diagnostic.reset(lsp.diagnostic.get_namespace(id, false), buf)
    vim.b[buf].orthos_client_id = nil
  end
end

api.nvim_create_autocmd("FileType", {
  group = api.nvim_create_augroup("Orthos", { clear = true }),
  callback = function(event)
    if vim.tbl_contains(filetypes, event.match) and not vim.b[event.buf].orthos_disabled then
      start(event.buf)
    else
      detach(event.buf)
    end
  end,
})

api.nvim_create_user_command("OrthosDisable", function()
  vim.b.orthos_disabled = true
  detach(api.nvim_get_current_buf())
end, { desc = "Отключить Orthos для этого документа" })

api.nvim_create_user_command("OrthosEnable", function()
  vim.b.orthos_disabled = false
  start(api.nvim_get_current_buf())
end, { desc = "Подключить Orthos к этому документу" })

api.nvim_create_user_command("OrthosExplain", function()
  local id = attached(api.nvim_get_current_buf())
  if not id then
    vim.notify("Orthos не подключён. Введите :OrthosEnable")
    return
  end
  vim.diagnostic.open_float({
    namespace = lsp.diagnostic.get_namespace(id, false),
    scope = "cursor",
    header = "Orthos",
    border = "rounded",
    source = false,
  })
end, { desc = "Объяснить подчёркивание под курсором" })
