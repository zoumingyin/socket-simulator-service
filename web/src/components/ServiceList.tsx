import React from 'react';
import { List, Tag, Button, Popconfirm, Empty, Space, Typography } from 'antd';
import { ExperimentOutlined, DeleteOutlined, ExportOutlined } from '@ant-design/icons';
import type { Service } from '../types';
import { serviceBase } from '../api';

interface Props {
  services: Service[];
  currentId?: string;
  onSelect: (s: Service) => void;
  onTest: (s: Service) => void;
  onDelete: (s: Service) => void;
}

const { Text } = Typography;

export default function ServiceList({ services, currentId, onSelect, onTest, onDelete }: Props) {
  if (!services.length) {
    return <Empty description="暂无服务" style={{ marginTop: 40 }} />;
  }
  return (
    <List
      dataSource={services}
      style={{ padding: '8px 12px' }}
      renderItem={(s) => (
        <List.Item
          onClick={() => onSelect(s)}
          style={{
            cursor: 'pointer',
            padding: '10px 12px',
            borderRadius: 8,
            marginBottom: 8,
            border: '1px solid #e3e8ef',
            background: s.id === currentId ? '#eff6ff' : '#fff',
            borderColor: s.id === currentId ? '#2563eb' : '#e3e8ef'
          }}
          actions={[
            <Button
              key="visit"
              type="link"
              size="small"
              icon={<ExportOutlined />}
              onClick={(e) => {
                e.stopPropagation();
                serviceBase(s).then((base) =>
                  window.open(`${base}${s.basePath}`, '_blank')
                );
              }}
            >
              访问
            </Button>,
            <Button
              key="test"
              type="link"
              size="small"
              icon={<ExperimentOutlined />}
              onClick={(e) => {
                e.stopPropagation();
                onTest(s);
              }}
            >
              测试
            </Button>,
            <Popconfirm
              key="del"
              title="确认删除？"
              okText="删除"
              okButtonProps={{ danger: true }}
              cancelText="取消"
              onConfirm={(e) => {
                e?.stopPropagation();
                onDelete(s);
              }}
              onCancel={(e) => e?.stopPropagation()}
            >
              <Button
                type="link"
                size="small"
                danger
                icon={<DeleteOutlined />}
                onClick={(e) => e.stopPropagation()}
              >
                删除
              </Button>
            </Popconfirm>
          ]}
        >
          <List.Item.Meta
            title={<Text strong>{s.name}</Text>}
            description={
              <Space direction="vertical" size={2}>
                <Text type="secondary" style={{ fontFamily: 'monospace', fontSize: 12 }}>
                  {s.basePath}
                </Text>
                <Space size={4}>
                  <Tag color={s.enabled ? 'green' : 'default'} style={{ marginInlineEnd: 0 }}>
                    {s.enabled ? '启用' : '停用'}
                  </Tag>
                  {s.port ? (
                    <Tag color="blue" style={{ marginInlineEnd: 0 }}>
                      端口 {s.port}
                    </Tag>
                  ) : (
                    <Tag style={{ marginInlineEnd: 0 }}>主端口</Tag>
                  )}
                  <Tag style={{ marginInlineEnd: 0 }}>{s.rules?.length || 0} 条规则</Tag>
                </Space>
              </Space>
            }
          />
        </List.Item>
      )}
    />
  );
}
