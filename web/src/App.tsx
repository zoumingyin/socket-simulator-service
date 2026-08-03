import React, { useCallback, useEffect, useState } from 'react';
import {
  Layout,
  Typography,
  Badge,
  Button,
  Switch,
  Tabs,
  Empty,
  Spin,
  Space,
  Tag,
  Popconfirm,
  App as AntApp,
  Tooltip
} from 'antd';
import {
  PlusOutlined,
  DeleteOutlined,
  ReloadOutlined,
  ApiOutlined,
  ExperimentOutlined
} from '@ant-design/icons';
import type { Service } from './types';
import { api, resolveApiBase } from './api';
import ServiceList from './components/ServiceList';
import ConfigPanel from './components/ConfigPanel';
import RulePanel from './components/RulePanel';
import TestPanel from './components/TestPanel';
import AddServiceModal from './components/AddServiceModal';

const { Header, Sider, Content } = Layout;
const { Title, Text } = Typography;

export default function App() {
  const { message } = AntApp.useApp();
  const [services, setServices] = useState<Service[]>([]);
  const [current, setCurrent] = useState<Service | null>(null);
  const [loading, setLoading] = useState(false);
  const [health, setHealth] = useState<'ok' | 'err'>('err');
  const [apiBase, setApiBase] = useState<string>('');
  useEffect(() => {
    resolveApiBase().then(setApiBase);
  }, []);
  const [addOpen, setAddOpen] = useState(false);
  const [activeTab, setActiveTab] = useState('config');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const data = await api.list();
      setServices(data.services || []);
      setCurrent((prev) => {
        if (!prev) return data.services && data.services[0] ? data.services[0] : null;
        const found = (data.services || []).find((s) => s.id === prev.id);
        return found || null;
      });
    } catch (e: any) {
      message.error('加载服务失败：' + e.message);
    } finally {
      setLoading(false);
    }
  }, [message]);

  const checkHealth = useCallback(async () => {
    try {
      await api.health();
      setHealth('ok');
    } catch {
      setHealth('err');
    }
  }, []);

  useEffect(() => {
    checkHealth();
    load();
    const t = setInterval(checkHealth, 15000);
    return () => clearInterval(t);
  }, [checkHealth, load]);

  const select = (s: Service) => {
    setCurrent(s);
    setActiveTab('config');
  };

  const toggleEnabled = async (checked: boolean) => {
    if (!current) return;
    const id = current.id;
    try {
      const data = await api.update(id, { enabled: checked });
      setCurrent(data.service);
      setServices((list) => list.map((s) => (s.id === id ? data.service : s)));
      message.success(checked ? '服务已启用，接口可访问' : '服务已停用');
    } catch (e: any) {
      message.error('操作失败：' + e.message);
    }
  };

  const confirmDelete = async () => {
    if (!current) return;
    const id = current.id;
    try {
      await api.remove(id);
      message.success('已删除服务');
      setCurrent(null);
      await load();
    } catch (e: any) {
      message.error('删除失败：' + e.message);
    }
  };

  const onServiceAdded = (s: Service) => {
    setAddOpen(false);
    setCurrent(s);
    setActiveTab('config');
    load();
    message.success('服务已创建，接口可访问：' + s.basePath);
  };

  const onServiceUpdated = (s: Service) => {
    setCurrent(s);
    setServices((list) => list.map((x) => (x.id === s.id ? s : x)));
  };

  return (
    <Layout style={{ height: '100vh' }}>
      <Header
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          background: '#fff',
          borderBottom: '1px solid #e3e8ef',
          padding: '0 24px'
        }}
      >
        <Space style={{ flex: 1, minWidth: 0 }}>
          <ApiOutlined style={{ fontSize: 22, color: '#2563eb', flexShrink: 0 }} />
          <div style={{ minWidth: 0, overflow: 'hidden' }}>
            <Title
              level={4}
              style={{ margin: 0, whiteSpace: 'nowrap' }}
              ellipsis={{ tooltip: true }}
            >
              HTTP 服务后台管理系统
            </Title>
            <Text
              type="secondary"
              style={{ fontSize: 12, display: 'block' }}
              ellipsis={{ tooltip: true }}
            >
              管理 HTTP 服务增删改查，并自动创建可访问的 Mock 接口
            </Text>
          </div>
        </Space>
        <Space size="large">
          <Badge
            status={health === 'ok' ? 'success' : 'error'}
            text={health === 'ok' ? '系统正常' : '系统异常'}
          />
          <Tooltip title="刷新列表">
            <Button icon={<ReloadOutlined />} onClick={load} />
          </Tooltip>
        </Space>
      </Header>

      <Layout>
        <Sider width={330} theme="light" style={{ borderRight: '1px solid #e3e8ef' }}>
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              padding: '12px 16px',
              borderBottom: '1px solid #e3e8ef'
            }}
          >
            <Text strong>服务列表（{services.length}）</Text>
            <Button type="primary" size="small" icon={<PlusOutlined />} onClick={() => setAddOpen(true)}>
              新增服务
            </Button>
          </div>
          <Spin spinning={loading}>
            <ServiceList
              services={services}
              currentId={current?.id}
              onSelect={select}
              onTest={(s) => {
                setCurrent(s);
                setActiveTab('test');
              }}
              onDelete={(s) => {
                if (current?.id === s.id) confirmDelete();
                else api.remove(s.id).then(() => { message.success('已删除'); load(); }).catch((e: any) => message.error(e.message));
              }}
            />
          </Spin>
        </Sider>

        <Content style={{ padding: 24, overflow: 'auto' }}>
          {!current ? (
            <div style={{ height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
              <Empty description="请选择左侧服务，或点击「新增服务」" />
            </div>
          ) : (
            <>
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  marginBottom: 16
                }}
              >
                <Space direction="vertical" size={4}>
                  <Title level={3} style={{ margin: 0 }}>
                    {current.name}
                  </Title>
                  <Tag color="blue" style={{ fontFamily: 'monospace', fontSize: 13 }}>
                    {apiBase}
                    {current.basePath}
                  </Tag>
                </Space>
                <Space>
                  <Space size={6}>
                    <Text type="secondary">启用</Text>
                    <Switch checked={current.enabled} onChange={toggleEnabled} />
                  </Space>
                  <Popconfirm
                    title="确认删除该服务？"
                    description="删除后其 HTTP 接口将不可访问"
                    okText="删除"
                    okButtonProps={{ danger: true }}
                    cancelText="取消"
                    onConfirm={confirmDelete}
                  >
                    <Button danger icon={<DeleteOutlined />}>
                      删除
                    </Button>
                  </Popconfirm>
                </Space>
              </div>

              <Tabs
                activeKey={activeTab}
                onChange={setActiveTab}
                items={[
                  {
                    key: 'config',
                    label: '服务配置',
                    children: <ConfigPanel service={current} onSaved={onServiceUpdated} />
                  },
                  {
                    key: 'rules',
                    label: '模拟规则',
                    children: <RulePanel service={current} onSaved={onServiceUpdated} />
                  },
                  {
                    key: 'test',
                    label: (
                      <span>
                        <ExperimentOutlined /> 接口测试
                      </span>
                    ),
                    children: <TestPanel service={current} />
                  }
                ]}
              />
            </>
          )}
        </Content>
      </Layout>

      <AddServiceModal open={addOpen} onClose={() => setAddOpen(false)} onCreated={onServiceAdded} />
    </Layout>
  );
}
