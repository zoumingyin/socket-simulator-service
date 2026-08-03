import React, { useState } from 'react';
import {
  Table,
  Button,
  Tag,
  Modal,
  Form,
  Input,
  InputNumber,
  Select,
  Popconfirm,
  App as AntApp,
  Space,
  Typography
} from 'antd';
import { PlusOutlined, EditOutlined, DeleteOutlined, FormatPainterOutlined } from '@ant-design/icons';
import type { ColumnsType } from 'antd/es/table';
import type { Service, MockRule } from '../types';
import { api } from '../api';

interface Props {
  service: Service;
  onSaved: (s: Service) => void;
}

interface RuleFormValues {
  method: string;
  path: string;
  statusCode: number;
  delay: number;
  contentType: string;
  response: string;
  description: string;
}

const METHODS = ['ALL', 'GET', 'POST', 'PUT', 'DELETE', 'PATCH'];

export default function RulePanel({ service, onSaved }: Props) {
  const { message } = AntApp.useApp();
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<MockRule | null>(null);
  const [saving, setSaving] = useState(false);
  const [form] = Form.useForm<RuleFormValues>();

  const openAdd = () => {
    setEditing(null);
    form.setFieldsValue({
      method: 'GET',
      path: '/',
      statusCode: 200,
      delay: 0,
      contentType: 'application/json',
      response: '{\n  "message": "ok"\n}',
      description: ''
    });
    setOpen(true);
  };

  const formatResponse = () => {
    const raw = form.getFieldValue('response');
    try {
      const parsed = JSON.parse(raw);
      form.setFieldValue('response', JSON.stringify(parsed, null, 2));
    } catch {
      message.error('不是合法的 JSON，无法格式化');
    }
  };

  const openEdit = (rule: MockRule) => {
    setEditing(rule);
    form.setFieldsValue({
      method: rule.method,
      path: rule.path,
      statusCode: rule.statusCode,
      delay: rule.delay || 0,
      contentType: rule.contentType,
      response: rule.response,
      description: rule.description || ''
    });
    setOpen(true);
  };

  const handleDelete = async (ruleId: string) => {
    const rules = (service.rules || []).filter((r) => r.id !== ruleId);
    try {
      const data = await api.updateRules(service.id, rules);
      onSaved(data.service);
      message.success('规则已删除');
    } catch (e: any) {
      message.error('删除失败：' + e.message);
    }
  };

  const onOk = async () => {
    const values = await form.validateFields();
    const rules = (service.rules || []).map((r) => ({ ...r }));
    const newRule: MockRule = {
      id: editing?.id,
      method: values.method,
      path: values.path || '/',
      statusCode: values.statusCode,
      delay: values.delay || 0,
      contentType: values.contentType || 'application/json',
      response: values.response,
      description: values.description
    };
    if (editing) {
      const idx = rules.findIndex((r) => r.id === editing.id);
      if (idx >= 0) rules[idx] = newRule;
      else rules.push(newRule);
    } else {
      rules.push(newRule);
    }
    setSaving(true);
    try {
      const data = await api.updateRules(service.id, rules);
      onSaved(data.service);
      setOpen(false);
      message.success('规则已保存');
    } catch (e: any) {
      message.error('保存失败：' + e.message);
    } finally {
      setSaving(false);
    }
  };

  const columns: ColumnsType<MockRule> = [
    {
      title: '方法',
      dataIndex: 'method',
      width: 80,
      render: (m: string) => <Tag color="geekblue">{m}</Tag>
    },
    {
      title: '路径',
      dataIndex: 'path',
      render: (p: string) => (
        <Typography.Text code>{service.basePath + (p === '/' ? '' : p)}</Typography.Text>
      )
    },
    {
      title: '状态码',
      dataIndex: 'statusCode',
      width: 80
    },
    {
      title: '描述',
      dataIndex: 'description',
      ellipsis: true,
      render: (d: string) => d || <Typography.Text type="secondary">—</Typography.Text>
    },
    {
      title: '操作',
      width: 130,
      render: (_, rule) => (
        <Space>
          <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEdit(rule)}>
            编辑
          </Button>
          <Popconfirm
            title="确认删除该规则？"
            okText="删除"
            okButtonProps={{ danger: true }}
            cancelText="取消"
            onConfirm={() => handleDelete(rule.id!)}
          >
            <Button type="link" size="small" danger icon={<DeleteOutlined />}>
              删除
            </Button>
          </Popconfirm>
        </Space>
      )
    }
  ];

  return (
    <div style={{ maxWidth: 920 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 12 }}>
        <Typography.Title level={5} style={{ margin: 0 }}>
          模拟数据规则（{service.rules?.length || 0}）
        </Typography.Title>
        <Button type="primary" size="small" icon={<PlusOutlined />} onClick={openAdd}>
          新增规则
        </Button>
      </div>

      <Table
        rowKey={(r) => r.id || Math.random().toString()}
        columns={columns}
        dataSource={service.rules || []}
        pagination={false}
        size="middle"
        locale={{ emptyText: '暂无规则，点击右上角新增' }}
      />

      <Modal
        title={editing ? '编辑规则' : '新增规则'}
        open={open}
        onOk={onOk}
        onCancel={() => setOpen(false)}
        confirmLoading={saving}
        destroyOnClose
        width={640}
      >
        <Form form={form} layout="vertical" style={{ marginTop: 12 }}>
          <Space size={12} style={{ display: 'flex' }}>
            <Form.Item label="方法" name="method" style={{ width: 160 }}>
              <Select options={METHODS.map((m) => ({ label: m, value: m }))} />
            </Form.Item>
            <Form.Item label="路径（相对 basePath）" name="path" style={{ flex: 1 }}>
              <Input placeholder="如 /:id 或 / 或 /list/*" />
            </Form.Item>
          </Space>
          <Space size={12} style={{ display: 'flex' }}>
            <Form.Item label="状态码" name="statusCode" style={{ width: 160 }}>
              <InputNumber min={100} max={599} style={{ width: '100%' }} />
            </Form.Item>
            <Form.Item label="延迟(ms)" name="delay" style={{ width: 160 }}>
              <InputNumber min={0} max={30000} style={{ width: '100%' }} />
            </Form.Item>
            <Form.Item label="Content-Type" name="contentType" style={{ flex: 1 }}>
              <Input />
            </Form.Item>
          </Space>
          <Form.Item
            label={
              <span style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', width: '100%' }}>
                <span>响应体（模板：{`{{path.id}} {{query.x}} {{body.name}} {{now}} {{random}}`}）</span>
                <Button type="link" size="small" icon={<FormatPainterOutlined />} onClick={formatResponse}>
                  格式化 JSON
                </Button>
              </span>
            }
            name="response"
          >
            <Input.TextArea rows={7} placeholder='{"id":"{{path.id}}","name":"用户{{path.id}}"}' />
          </Form.Item>
          <Form.Item label="描述" name="description">
            <Input placeholder="规则说明" />
          </Form.Item>
        </Form>
      </Modal>
    </div>
  );
}
