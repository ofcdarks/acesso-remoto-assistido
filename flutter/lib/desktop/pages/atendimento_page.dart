// Acesso assistido: as telas desta versão modificada do RustDesk.
//   AtendimentoInicio  a janela do programa do cliente, sempre visível enquanto ele está aberto
//   AtendimentoAceite  a pergunta "aceita?" e, depois do sim, o aviso com o botão de encerrar
//   AtendimentoSobre   autores, licença e código-fonte (também no programa de quem atende)

import 'dart:async';

import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:url_launcher/url_launcher_string.dart';
import 'package:window_manager/window_manager.dart';

import '../../common.dart' hide Dialog;
import '../../models/platform_model.dart';
import '../../models/server_model.dart';
import '../widgets/windows_cm_window_position.dart';

const kCodigoFonte = 'https://github.com/ofcdarks/acesso-remoto-assistido';
const kAtendimentoInicioTamanho = Size(420, 330);
const _kFaixaTamanho = Size(360, 176);

const _fundo = Color(0xFF0F0E0D);
const _creme = Color(0xFFEFE6D2);
const _creme2 = Color(0xFFCFC5B2);
const _linha = Color(0xFF3B352E);
const _kraft = Color(0xFFD9B48A);
const _vermelho = Color(0xFFD2312F);
const _titulo = TextStyle(
    fontFamily: 'Impact', fontSize: 25, height: 1.15, color: _creme);
const _texto = TextStyle(fontSize: 14, height: 1.45, color: _creme2);

class AtendimentoInicio extends StatefulWidget {
  const AtendimentoInicio({Key? key}) : super(key: key);

  @override
  State<AtendimentoInicio> createState() => _AtendimentoInicioState();
}

class _AtendimentoInicioState extends State<AtendimentoInicio> with WindowListener {
  static const _telas = {
    'conectando': [
      'Abrindo o suporte',
      'Preparando um acesso que vale só para este atendimento.'
    ],
    'esperando': [
      'Tudo pronto',
      'Ninguém está vendo a sua tela. Quando o suporte chamar, você escolhe se aceita.'
    ],
    'perguntando': [
      'O suporte quer entrar',
      'Responda na janela do canto da tela.'
    ],
    'atendendo': [
      'Atendimento em andamento',
      'O suporte está vendo e mexendo nesta tela. Você pode encerrar quando quiser.'
    ],
    'fim': [
      'Atendimento encerrado',
      'Ninguém mais tem acesso ao seu computador.'
    ],
  };

  String _fase = 'conectando';
  Timer? _relogio;

  @override
  void initState() {
    super.initState();
    windowManager.addListener(this);
    _relogio = Timer.periodic(const Duration(milliseconds: 400), (_) {
      final fase = bind.mainAtendimentoFase();
      if (fase != _fase) setState(() => _fase = fase);
    });
  }

  @override
  void dispose() {
    _relogio?.cancel();
    windowManager.removeListener(this);
    super.dispose();
  }

  /// Fechar a janela é encerrar: o programa não continua escondido.
  @override
  void onWindowClose() => bind.mainAtendimentoEncerrar();

  @override
  Widget build(BuildContext context) {
    final tela = _telas[_fase] ?? _telas['fim']!;
    return _Moldura(
      aoFechar: bind.mainAtendimentoEncerrar,
      filhos: [
        Text(tela[0], style: _titulo),
        const SizedBox(height: 10),
        Text(tela[1], style: _texto),
        const Spacer(),
        if (_fase != 'fim')
          _Botao(
            _fase == 'atendendo' ? 'Encerrar agora' : 'Cancelar',
            bind.mainAtendimentoEncerrar,
            cheio: _fase == 'atendendo',
          ),
        const SizedBox(height: 8),
        TextButton(
          onPressed: () => showDialog(
            context: context,
            builder: (context) => Dialog(
              backgroundColor: _fundo,
              insetPadding: const EdgeInsets.all(12),
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(20),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const AtendimentoSobre(),
                    const SizedBox(height: 12),
                    _Botao('Fechar', () => Navigator.pop(context)),
                  ],
                ),
              ),
            ),
          ),
          child: const Text('Sobre o programa de acesso',
              style: TextStyle(fontSize: 13, color: _kraft)),
        ),
      ],
    );
  }
}

class AtendimentoAceite extends StatefulWidget {
  const AtendimentoAceite({Key? key}) : super(key: key);

  @override
  State<AtendimentoAceite> createState() => _AtendimentoAceiteState();
}

class _AtendimentoAceiteState extends State<AtendimentoAceite>
    with WindowListener {
  static const _regras = [
    'Você vê tudo na tela e pode encerrar a qualquer hora no botão vermelho.',
    'O acesso vale só para este atendimento e acaba junto com ele.',
    'O suporte pode colar textos e arquivos aqui. O que você copia não vai para ele.',
    'Feche antes o que for particular, como banco e mensagens.',
    'Usa o banco neste computador? A segurança do banco pode bloquear programas de acesso. Nesse caso, prefira mensagem.',
  ];

  @override
  void initState() {
    super.initState();
    windowManager.addListener(this);
    gFFI.serverModel.updateClientState();
  }

  @override
  void dispose() {
    windowManager.removeListener(this);
    super.dispose();
  }

  /// O aviso não some nem toma a tela: Win+D e parecidos não valem para ele.
  @override
  void onWindowMinimize() => windowManager.restore();

  @override
  void onWindowMaximize() => windowManager.unmaximize();

  void _aceitar(Client cliente) {
    gFFI.serverModel.sendLoginResponse(cliente, true);
    setWindowsCmWindowBounds(_kFaixaTamanho);
  }

  @override
  Widget build(BuildContext context) {
    final todos = Provider.of<ServerModel>(context).clients;
    final clientes = todos.where((c) => !c.disconnected);
    if (clientes.isEmpty) {
      // Acabou: o aviso não pode continuar na tela dizendo que há alguém aqui.
      if (todos.isNotEmpty) windowManager.close();
      return const ColoredBox(color: _fundo);
    }
    final cliente = clientes.first;
    void encerrar() => bind.cmCloseConnection(connId: cliente.id);

    if (cliente.authorized) {
      return _Moldura(cor: _vermelho, filhos: [
        const Text('O suporte está vendo e mexendo nesta tela',
            style: TextStyle(
                fontSize: 14.5,
                height: 1.35,
                fontWeight: FontWeight.w600,
                color: Colors.white)),
        const Spacer(),
        _Botao('Encerrar agora', encerrar, claro: true),
      ]);
    }
    return _Moldura(filhos: [
      const Text('O suporte quer entrar no seu computador', style: _titulo),
      const SizedBox(height: 14),
      Expanded(
        child: ListView(children: [
          for (final regra in _regras)
            Padding(
              padding: const EdgeInsets.only(bottom: 10),
              child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                const Padding(
                  padding: EdgeInsets.only(top: 2, right: 8),
                  child: Icon(Icons.check, size: 16, color: _kraft),
                ),
                Expanded(
                    child: Text(regra,
                        style: _texto.copyWith(fontSize: 13.5, height: 1.4))),
              ]),
            ),
        ]),
      ),
      // Só com o mouse: quem estava digitando quando a janela apareceu não aceita sem querer.
      ExcludeFocus(
          child: _Botao('Aceitar', () => _aceitar(cliente), cheio: true)),
      const SizedBox(height: 8),
      _Botao('Recusar', encerrar),
      const SizedBox(height: 10),
      const Text('Sem resposta em 2 minutos, o pedido é cancelado.',
          textAlign: TextAlign.center,
          style: TextStyle(fontSize: 12.5, color: _creme2)),
    ]);
  }
}

class AtendimentoSobre extends StatelessWidget {
  const AtendimentoSobre({Key? key}) : super(key: key);

  Widget _link(String nome, String endereco) => InkWell(
        onTap: () => launchUrlString(endereco),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: Text(nome,
              style: const TextStyle(
                  fontSize: 14,
                  color: _kraft,
                  decoration: TextDecoration.underline,
                  decorationColor: _kraft)),
        ),
      );

  @override
  Widget build(BuildContext context) {
    return SelectionArea(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(bind.mainGetAppNameSync(), style: _titulo),
          const SizedBox(height: 8),
          FutureBuilder<String>(
            future: bind.mainGetVersion(),
            builder: (_, versao) => Text(
                'Versão modificada em dezembro de 2026, a partir do programa livre RustDesk ${versao.data ?? ''}.',
                style: _texto),
          ),
          const SizedBox(height: 8),
          const Text(
              'Copyright © Purslane Tech Pte. Ltd. e colaboradores do RustDesk.\nLicença GNU AGPL-3.0, sem garantia: você pode usar, estudar, copiar e modificar.',
              style: _texto),
          const SizedBox(height: 8),
          _link('Código-fonte desta versão', kCodigoFonte),
          _link('Texto da licença', '$kCodigoFonte/blob/HEAD/LICENCE'),
        ],
      ),
    );
  }
}

class _Moldura extends StatelessWidget {
  final List<Widget> filhos;
  final Color cor;
  final VoidCallback? aoFechar;

  const _Moldura({required this.filhos, this.cor = _fundo, this.aoFechar});

  @override
  Widget build(BuildContext context) {
    return Material(
      color: cor,
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        GestureDetector(
          behavior: HitTestBehavior.opaque,
          onPanStart: (_) => windowManager.startDragging(),
          child: Container(
            height: 42,
            padding: const EdgeInsets.only(left: 16),
            decoration: BoxDecoration(
                border: Border(
                    bottom: BorderSide(
                        color: cor == _fundo ? _linha : Colors.white24))),
            child: Row(children: [
              loadIcon(20),
              const SizedBox(width: 9),
              Expanded(
                child: Text(bind.mainGetAppNameSync(),
                    style: const TextStyle(
                        fontSize: 13.5,
                        fontWeight: FontWeight.w600,
                        color: _creme)),
              ),
              if (aoFechar != null)
                IconButton(
                  tooltip: 'Encerrar',
                  icon: const Icon(Icons.close, size: 18, color: _creme2),
                  onPressed: aoFechar,
                ),
            ]),
          ),
        ),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(20, 16, 20, 14),
            child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: filhos),
          ),
        ),
      ]),
    );
  }
}

class _Botao extends StatelessWidget {
  final String nome;
  final VoidCallback acao;
  final bool cheio;
  final bool claro;

  const _Botao(this.nome, this.acao, {this.cheio = false, this.claro = false});

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 44,
      child: TextButton(
        onPressed: acao,
        style: TextButton.styleFrom(
          backgroundColor: claro
              ? Colors.white
              : cheio
                  ? _vermelho
                  : Colors.transparent,
          foregroundColor: claro ? _vermelho : _creme,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(10),
            side: BorderSide(
                color: cheio || claro ? Colors.transparent : _linha),
          ),
          textStyle: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600),
        ),
        child: Text(nome),
      ),
    );
  }
}
