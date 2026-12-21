require 'open3'

# Ponte entre o Rails e o motor de ML do serviço Rust.
#
# O binário expõe `--inteligencia`, que lê o SQLite e devolve um JSON com a
# inferência de propensão das prospecções, o potencial dos clientes, as
# recomendações de alunos por projeto e o resumo das prestações por área/curso.
# Sem o binário disponível a tela é informada da indisponibilidade, nunca
# recebe dados fabricados pelo Rails.
class InteligenciaClientes
  Resultado = Struct.new(:dados, :erro, keyword_init: true)

  TIMEOUT = 25

  # Status usado quando o processo é encerrado por timeout (mesma interface
  # mínima de Process::Status exigida por #executar).
  StatusTimeout = Struct.new(:exitstatus) do
    def success?
      false
    end
  end

  def self.gerar
    new.executar
  end

  def executar
    bin = binario
    return falha('serviço Rust não encontrado (defina EJM_RUST_BIN ou compile rust-service)') if bin.nil?

    stdout, stderr, status = executar_binario(bin)
    unless status.success?
      return falha(stderr.strip.empty? ? "serviço Rust retornou código #{status.exitstatus}" : stderr.strip)
    end

    dados = JSON.parse(stdout)
    return falha('resposta inválida do serviço Rust') unless dados.is_a?(Hash)

    Resultado.new(dados: dados, erro: nil)
  rescue JSON::ParserError
    falha('resposta inválida do serviço Rust')
  rescue StandardError => e
    falha("#{e.class}: #{e.message}")
  end

  private

  def binario
    candidatos = [
      ENV['EJM_RUST_BIN'],
      Rails.root.join('../ejm-rust-service').to_s,
      Rails.root.join('../ejm-rust-service.exe').to_s,
      Rails.root.join('../rust-service/target/release/ejm-rust-service').to_s,
      Rails.root.join('../rust-service/target/release/ejm-rust-service.exe').to_s,
      Rails.root.join('../rust-service/target/debug/ejm-rust-service').to_s,
      Rails.root.join('../rust-service/target/debug/ejm-rust-service.exe').to_s,
      '/usr/bin/ejm-rust-service'
    ].compact

    candidatos.find { |caminho| File.executable?(caminho) && !File.directory?(caminho) }
  end

  def executar_binario(bin)
    ambiente = { 'EJM_DB_PATH' => caminho_banco }
    Open3.popen3(ambiente, bin, '--inteligencia', **opcoes_processo) do |stdin, saida_io, erro_io, wait_thr|
      stdin.close
      saida = Thread.new { saida_io.read }
      erro = Thread.new { erro_io.read }

      if wait_thr.join(TIMEOUT).nil?
        encerrar_processo(wait_thr.pid)
        saida.kill
        erro.kill
        return [nil, 'tempo esgotado ao executar o serviço Rust', StatusTimeout.new(nil)]
      end

      [saida.value.to_s, erro.value.to_s, wait_thr.value]
    end
  end

  def opcoes_processo
    Gem.win_platform? ? {} : { pgroup: true }
  end

  def encerrar_processo(pid)
    if Gem.win_platform?
      Process.kill('KILL', pid)
    else
      Process.kill('KILL', -pid)
    end
  rescue StandardError
    nil
  end

  # O Rust lê o mesmo SQLite configurado no ActiveRecord (inclui o caminho
  # portátil do AppImage via EJM_DATA_DIR/database.yml).
  def caminho_banco
    config = ActiveRecord::Base.connection_db_config.configuration_hash
    banco = config[:database].to_s
    return banco if banco.empty? || banco == ':memory:'

    File.expand_path(banco, Rails.root)
  end

  def falha(mensagem)
    Resultado.new(dados: nil, erro: mensagem)
  end
end
