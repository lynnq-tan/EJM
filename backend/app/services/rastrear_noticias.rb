require 'open3'

# Ponte entre o Rails e o serviço Rust para rastreamento de notícias.
#
# O serviço gRPC não é consumido diretamente pelo Rails (evita compilar a gem
# `grpc` no AppImage); em vez disso o mesmo binário expõe o modo de linha de
# comando `--rastrear NOME`, que imprime JSON. Sem o binário disponível a
# funcionalidade é reportada como indisponível, nunca escondida.
class RastrearNoticias
  Resultado = Struct.new(:noticias, :periodo_contrato, :status, :erro, keyword_init: true)

  TIMEOUT = 25

  def self.para(empresa_nome)
    new(empresa_nome).executar
  end

  def initialize(empresa_nome)
    @empresa_nome = empresa_nome.to_s.strip
  end

  def executar
    return falha('nome da empresa não informado') if @empresa_nome.empty?

    bin = binario
    return falha("serviço Rust não encontrado (defina EJM_RUST_BIN ou compile rust-service)") if bin.nil?

    stdout, stderr, status = executar_binario(bin)
    unless status.success?
      return falha(stderr.strip.empty? ? "serviço Rust retornou código #{status.exitstatus}" : stderr.strip)
    end

    dados = JSON.parse(stdout)
    Resultado.new(
      noticias: Array(dados['noticias']),
      periodo_contrato: dados['periodo_contrato'].to_s,
      status: dados['status'].to_s,
      erro: nil
    )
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
    Open3.capture3(bin, '--rastrear', @empresa_nome)
  end

  def falha(mensagem)
    Resultado.new(noticias: [], periodo_contrato: '', status: 'erro', erro: mensagem)
  end
end
