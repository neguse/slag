target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%dx.types.Handle = type { i8* }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind
declare i32 @dx.op.allocateRayQuery(i32, i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #0

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #2

; Function Attrs: nounwind
declare void @dx.op.rayQuery_TraceRayInline(i32, i32, %dx.types.Handle, i32, i32, float, float, float, float, float, float, float, float) #1

; Function Attrs: nounwind
declare i1 @dx.op.rayQuery_Proceed.i1(i32, i32) #1

; Function Attrs: nounwind readonly
declare i32 @dx.op.rayQuery_StateScalar.i32(i32, i32) #2

; Function Attrs: nounwind readonly
declare float @dx.op.rayQuery_StateScalar.f32(i32, i32) #2

; Function Attrs: nounwind readonly
declare float @dx.op.rayQuery_StateVector.f32(i32, i32, i8) #2

; Function Attrs: nounwind
declare void @dx.op.rayQuery_CommitNonOpaqueTriangleHit(i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.rayQuery_CommitProceduralPrimitiveHit(i32, i32, float) #1

; Function Attrs: nounwind
declare void @dx.op.rayQuery_Abort(i32, i32) #1

; Function Attrs: nounwind readonly
declare float @dx.op.rayQuery_StateMatrix.f32(i32, i32, i32, i8) #2

; Function Attrs: nounwind readnone
declare float @dx.op.tertiary.f32(i32, float, float, float) #0

; Function Attrs: nounwind readonly
declare i1 @dx.op.rayQuery_StateScalar.i1(i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @nearest() {
  %1 = call i32 @dx.op.allocateRayQuery(i32 178, i32 0)  ; AllocateRayQuery(constRayFlags)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %6 = call i32 @dx.op.threadId.i32(i32 93, i32 2)  ; ThreadId(component)
  %7 = uitofp i32 %4 to float
  %8 = uitofp i32 %5 to float
  %9 = uitofp i32 %6 to float
  %10 = call float @dx.op.dot3.f32(i32 55, float %7, float %8, float %9, float %7, float %8, float %9)  ; Dot3(ax,ay,az,bx,by,bz)
  %11 = call float @dx.op.unary.f32(i32 25, float %10)  ; Rsqrt(value)
  %12 = fmul fast float %7, %11
  %13 = fmul fast float %8, %11
  %14 = fmul fast float %9, %11
  call void @dx.op.rayQuery_TraceRayInline(i32 179, i32 %1, %dx.types.Handle %2, i32 16, i32 255, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %12, float %13, float %14, float 1.000000e+02)  ; RayQuery_TraceRayInline(rayQueryHandle,accelerationStructure,rayFlags,instanceInclusionMask,origin_X,origin_Y,origin_Z,tMin,direction_X,direction_Y,direction_Z,tMax)
  br label %15

; <label>:15                                      ; preds = %48, %0
  %16 = call i1 @dx.op.rayQuery_Proceed.i1(i32 180, i32 %1)  ; RayQuery_Proceed(rayQueryHandle)
  br i1 %16, label %20, label %17

; <label>:17                                      ; preds = %15
  %18 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 184, i32 %1)  ; RayQuery_CommittedStatus(rayQueryHandle)
  %19 = icmp eq i32 %18, 1
  br i1 %19, label %49, label %139

; <label>:20                                      ; preds = %15
  %21 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 185, i32 %1)  ; RayQuery_CandidateType(rayQueryHandle)
  %22 = icmp eq i32 %21, 0
  br i1 %22, label %23, label %33

; <label>:23                                      ; preds = %20
  %24 = call float @dx.op.rayQuery_StateScalar.f32(i32 199, i32 %1)  ; RayQuery_CandidateTriangleRayT(rayQueryHandle)
  %25 = fcmp ogt float %24, 1.000000e+00
  br i1 %25, label %26, label %29

; <label>:26                                      ; preds = %23
  %27 = call float @dx.op.rayQuery_StateVector.f32(i32 193, i32 %1, i8 0)  ; RayQuery_CandidateTriangleBarycentrics(rayQueryHandle,component)
  %28 = fcmp olt float %27, 5.000000e-01
  br label %29

; <label>:29                                      ; preds = %26, %23
  %30 = phi i1 [ false, %23 ], [ %28, %26 ]
  br i1 %30, label %31, label %32

; <label>:31                                      ; preds = %29
  call void @dx.op.rayQuery_CommitNonOpaqueTriangleHit(i32 182, i32 %1)  ; RayQuery_CommitNonOpaqueTriangleHit(rayQueryHandle)
  br label %32

; <label>:32                                      ; preds = %31, %29
  br label %48

; <label>:33                                      ; preds = %20
  %34 = call float @dx.op.rayQuery_StateVector.f32(i32 206, i32 %1, i8 1)  ; RayQuery_CandidateObjectRayDirection(rayQueryHandle,component)
  %35 = fcmp ogt float %34, 0.000000e+00
  br i1 %35, label %36, label %42

; <label>:36                                      ; preds = %33
  %37 = call float @dx.op.rayQuery_StateVector.f32(i32 205, i32 %1, i8 0)  ; RayQuery_CandidateObjectRayOrigin(rayQueryHandle,component)
  %38 = call float @dx.op.rayQuery_StateVector.f32(i32 205, i32 %1, i8 1)  ; RayQuery_CandidateObjectRayOrigin(rayQueryHandle,component)
  %39 = call float @dx.op.rayQuery_StateVector.f32(i32 205, i32 %1, i8 2)  ; RayQuery_CandidateObjectRayOrigin(rayQueryHandle,component)
  %40 = call float @dx.op.dot3.f32(i32 55, float %37, float %38, float %39, float %37, float %38, float %39)  ; Dot3(ax,ay,az,bx,by,bz)
  %41 = call float @dx.op.unary.f32(i32 24, float %40)  ; Sqrt(value)
  call void @dx.op.rayQuery_CommitProceduralPrimitiveHit(i32 183, i32 %1, float %41)  ; RayQuery_CommitProceduralPrimitiveHit(rayQueryHandle,t)
  br label %47

; <label>:42                                      ; preds = %33
  %43 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 204, i32 %1)  ; RayQuery_CandidatePrimitiveIndex(rayQueryHandle)
  %44 = icmp eq i32 %43, 7
  br i1 %44, label %45, label %46

; <label>:45                                      ; preds = %42
  call void @dx.op.rayQuery_Abort(i32 181, i32 %1)  ; RayQuery_Abort(rayQueryHandle)
  br label %46

; <label>:46                                      ; preds = %45, %42
  br label %47

; <label>:47                                      ; preds = %46, %36
  br label %48

; <label>:48                                      ; preds = %47, %32
  br label %15

; <label>:49                                      ; preds = %17
  %50 = call float @dx.op.rayQuery_StateScalar.f32(i32 200, i32 %1)  ; RayQuery_CommittedRayT(rayQueryHandle)
  %51 = call float @dx.op.rayQuery_StateVector.f32(i32 194, i32 %1, i8 0)  ; RayQuery_CommittedTriangleBarycentrics(rayQueryHandle,component)
  %52 = call float @dx.op.rayQuery_StateVector.f32(i32 194, i32 %1, i8 1)  ; RayQuery_CommittedTriangleBarycentrics(rayQueryHandle,component)
  %53 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 195, i32 %1)  ; RayQuery_RayFlags(rayQueryHandle)
  %54 = uitofp i32 %53 to float
  %55 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %1, i8 0)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %56 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %1, i8 1)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %57 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %1, i8 2)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %58 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %59 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %60 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %61 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %62 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %63 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %64 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %65 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %66 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %67 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %68 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %69 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %70 = fmul fast float %55, %58
  %71 = call float @dx.op.tertiary.f32(i32 46, float %56, float %61, float %70)  ; FMad(a,b,c)
  %72 = call float @dx.op.tertiary.f32(i32 46, float %57, float %64, float %71)  ; FMad(a,b,c)
  %73 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %67, float %72)  ; FMad(a,b,c)
  %74 = fmul fast float %55, %59
  %75 = call float @dx.op.tertiary.f32(i32 46, float %56, float %62, float %74)  ; FMad(a,b,c)
  %76 = call float @dx.op.tertiary.f32(i32 46, float %57, float %65, float %75)  ; FMad(a,b,c)
  %77 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %68, float %76)  ; FMad(a,b,c)
  %78 = fmul fast float %55, %60
  %79 = call float @dx.op.tertiary.f32(i32 46, float %56, float %63, float %78)  ; FMad(a,b,c)
  %80 = call float @dx.op.tertiary.f32(i32 46, float %57, float %66, float %79)  ; FMad(a,b,c)
  %81 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %69, float %80)  ; FMad(a,b,c)
  %82 = fadd fast float %50, %73
  %83 = fadd fast float %51, %77
  %84 = fadd fast float %52, %81
  %85 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %86 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %87 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %88 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %89 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %90 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %91 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %92 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %93 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %94 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %95 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %96 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %97 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %1, i8 0)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %98 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %1, i8 1)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %99 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %1, i8 2)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %100 = call float @dx.op.rayQuery_StateScalar.f32(i32 198, i32 %1)  ; RayQuery_RayTMin(rayQueryHandle)
  %101 = fmul fast float %85, %97
  %102 = call float @dx.op.tertiary.f32(i32 46, float %88, float %98, float %101)  ; FMad(a,b,c)
  %103 = call float @dx.op.tertiary.f32(i32 46, float %91, float %99, float %102)  ; FMad(a,b,c)
  %104 = call float @dx.op.tertiary.f32(i32 46, float %94, float %100, float %103)  ; FMad(a,b,c)
  %105 = fmul fast float %86, %97
  %106 = call float @dx.op.tertiary.f32(i32 46, float %89, float %98, float %105)  ; FMad(a,b,c)
  %107 = call float @dx.op.tertiary.f32(i32 46, float %92, float %99, float %106)  ; FMad(a,b,c)
  %108 = call float @dx.op.tertiary.f32(i32 46, float %95, float %100, float %107)  ; FMad(a,b,c)
  %109 = fmul fast float %87, %97
  %110 = call float @dx.op.tertiary.f32(i32 46, float %90, float %98, float %109)  ; FMad(a,b,c)
  %111 = call float @dx.op.tertiary.f32(i32 46, float %93, float %99, float %110)  ; FMad(a,b,c)
  %112 = call float @dx.op.tertiary.f32(i32 46, float %96, float %100, float %111)  ; FMad(a,b,c)
  %113 = fadd fast float %82, %104
  %114 = fadd fast float %83, %108
  %115 = fadd fast float %84, %112
  %116 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 207, i32 %1)  ; RayQuery_CommittedInstanceIndex(rayQueryHandle)
  %117 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 208, i32 %1)  ; RayQuery_CommittedInstanceID(rayQueryHandle)
  %118 = mul i32 %117, 2
  %119 = add i32 %116, %118
  %120 = uitofp i32 %119 to float
  %121 = fadd fast float %54, %120
  %122 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 210, i32 %1)  ; RayQuery_CommittedPrimitiveIndex(rayQueryHandle)
  %123 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 209, i32 %1)  ; RayQuery_CommittedGeometryIndex(rayQueryHandle)
  %124 = mul i32 %123, 2
  %125 = add i32 %122, %124
  %126 = uitofp i32 %125 to float
  %127 = fadd fast float %121, %126
  %128 = call i1 @dx.op.rayQuery_StateScalar.i1(i32 192, i32 %1)  ; RayQuery_CommittedTriangleFrontFace(rayQueryHandle)
  br i1 %128, label %134, label %129

; <label>:129                                     ; preds = %49
  %130 = fsub fast float -0.000000e+00, %113
  %131 = fsub fast float -0.000000e+00, %114
  %132 = fsub fast float -0.000000e+00, %115
  %133 = fsub fast float -0.000000e+00, %127
  br label %134

; <label>:134                                     ; preds = %129, %49
  %135 = phi float [ %113, %49 ], [ %130, %129 ]
  %136 = phi float [ %114, %49 ], [ %131, %129 ]
  %137 = phi float [ %115, %49 ], [ %132, %129 ]
  %138 = phi float [ %127, %49 ], [ %133, %129 ]
  br label %139

; <label>:139                                     ; preds = %134, %17
  %140 = phi float [ 0.000000e+00, %17 ], [ %135, %134 ]
  %141 = phi float [ 0.000000e+00, %17 ], [ %136, %134 ]
  %142 = phi float [ 0.000000e+00, %17 ], [ %137, %134 ]
  %143 = phi float [ 0.000000e+00, %17 ], [ %138, %134 ]
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 %4, i32 0, float %140, float %141, float %142, float %143, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { nounwind readonly }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 5}
!4 = !{!5, !8, null, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* undef, !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* undef, !"results", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 16}
!11 = !{void ()* @nearest, !"nearest", null, !4, !12}
!12 = !{i32 0, i64 33554448, i32 4, !13}
!13 = !{i32 8, i32 8, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%dx.types.Handle = type { i8* }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind
declare i32 @dx.op.allocateRayQuery(i32, i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #0

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #2

; Function Attrs: nounwind
declare void @dx.op.rayQuery_TraceRayInline(i32, i32, %dx.types.Handle, i32, i32, float, float, float, float, float, float, float, float) #1

; Function Attrs: nounwind
declare i1 @dx.op.rayQuery_Proceed.i1(i32, i32) #1

; Function Attrs: nounwind readonly
declare float @dx.op.rayQuery_StateScalar.f32(i32, i32) #2

; Function Attrs: nounwind readonly
declare float @dx.op.rayQuery_StateVector.f32(i32, i32, i8) #2

; Function Attrs: nounwind readonly
declare i32 @dx.op.rayQuery_StateScalar.i32(i32, i32) #2

; Function Attrs: nounwind readonly
declare float @dx.op.rayQuery_StateMatrix.f32(i32, i32, i32, i8) #2

; Function Attrs: nounwind readnone
declare float @dx.op.tertiary.f32(i32, float, float, float) #0

; Function Attrs: nounwind readonly
declare i1 @dx.op.rayQuery_StateScalar.i1(i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @several() {
  %1 = call i32 @dx.op.allocateRayQuery(i32 178, i32 0)  ; AllocateRayQuery(constRayFlags)
  %2 = alloca [3 x i32], align 4
  %3 = call i32 @dx.op.allocateRayQuery(i32 178, i32 1)  ; AllocateRayQuery(constRayFlags)
  %4 = getelementptr [3 x i32], [3 x i32]* %2, i32 0, i32 0
  store i32 %3, i32* %4, align 4
  %5 = call i32 @dx.op.allocateRayQuery(i32 178, i32 1)  ; AllocateRayQuery(constRayFlags)
  %6 = getelementptr [3 x i32], [3 x i32]* %2, i32 0, i32 1
  store i32 %5, i32* %6, align 4
  %7 = call i32 @dx.op.allocateRayQuery(i32 178, i32 1)  ; AllocateRayQuery(constRayFlags)
  %8 = getelementptr [3 x i32], [3 x i32]* %2, i32 0, i32 2
  store i32 %7, i32* %8, align 4
  %9 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %10 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %11 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %12 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %13 = call i32 @dx.op.threadId.i32(i32 93, i32 2)  ; ThreadId(component)
  br label %14

; <label>:14                                      ; preds = %121, %0
  %15 = phi i32 [ 0, %0 ], [ %137, %121 ]
  %16 = icmp slt i32 %15, 3
  br i1 %16, label %121, label %17

; <label>:17                                      ; preds = %14
  %18 = uitofp i32 %11 to float
  %19 = uitofp i32 %12 to float
  %20 = uitofp i32 %13 to float
  %21 = call float @dx.op.dot3.f32(i32 55, float %18, float %19, float %20, float %18, float %19, float %20)  ; Dot3(ax,ay,az,bx,by,bz)
  %22 = call float @dx.op.unary.f32(i32 25, float %21)  ; Rsqrt(value)
  %23 = fmul fast float %18, %22
  %24 = fmul fast float %19, %22
  %25 = fmul fast float %20, %22
  call void @dx.op.rayQuery_TraceRayInline(i32 179, i32 %1, %dx.types.Handle %9, i32 0, i32 255, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %23, float %24, float %25, float 1.000000e+01)  ; RayQuery_TraceRayInline(rayQueryHandle,accelerationStructure,rayFlags,instanceInclusionMask,origin_X,origin_Y,origin_Z,tMin,direction_X,direction_Y,direction_Z,tMax)
  %26 = call i1 @dx.op.rayQuery_Proceed.i1(i32 180, i32 %1)  ; RayQuery_Proceed(rayQueryHandle)
  %27 = urem i32 %11, 3
  %28 = getelementptr [3 x i32], [3 x i32]* %2, i32 0, i32 %27
  %29 = load i32, i32* %28, align 4
  %30 = call float @dx.op.rayQuery_StateScalar.f32(i32 200, i32 %29)  ; RayQuery_CommittedRayT(rayQueryHandle)
  %31 = load i32, i32* %28, align 4
  %32 = call float @dx.op.rayQuery_StateVector.f32(i32 194, i32 %31, i8 0)  ; RayQuery_CommittedTriangleBarycentrics(rayQueryHandle,component)
  %33 = call float @dx.op.rayQuery_StateVector.f32(i32 194, i32 %31, i8 1)  ; RayQuery_CommittedTriangleBarycentrics(rayQueryHandle,component)
  %34 = load i32, i32* %28, align 4
  %35 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 195, i32 %34)  ; RayQuery_RayFlags(rayQueryHandle)
  %36 = uitofp i32 %35 to float
  %37 = load i32, i32* %28, align 4
  %38 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %37, i8 0)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %39 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %37, i8 1)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %40 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %37, i8 2)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %41 = load i32, i32* %28, align 4
  %42 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 0, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %43 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 1, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %44 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 2, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %45 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 0, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %46 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 1, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %47 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 2, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %48 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 0, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %49 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 1, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %50 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 2, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %51 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 0, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %52 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 1, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %53 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %41, i32 2, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %54 = fmul fast float %38, %42
  %55 = call float @dx.op.tertiary.f32(i32 46, float %39, float %45, float %54)  ; FMad(a,b,c)
  %56 = call float @dx.op.tertiary.f32(i32 46, float %40, float %48, float %55)  ; FMad(a,b,c)
  %57 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %51, float %56)  ; FMad(a,b,c)
  %58 = fmul fast float %38, %43
  %59 = call float @dx.op.tertiary.f32(i32 46, float %39, float %46, float %58)  ; FMad(a,b,c)
  %60 = call float @dx.op.tertiary.f32(i32 46, float %40, float %49, float %59)  ; FMad(a,b,c)
  %61 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %52, float %60)  ; FMad(a,b,c)
  %62 = fmul fast float %38, %44
  %63 = call float @dx.op.tertiary.f32(i32 46, float %39, float %47, float %62)  ; FMad(a,b,c)
  %64 = call float @dx.op.tertiary.f32(i32 46, float %40, float %50, float %63)  ; FMad(a,b,c)
  %65 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %53, float %64)  ; FMad(a,b,c)
  %66 = fadd fast float %30, %57
  %67 = fadd fast float %32, %61
  %68 = fadd fast float %33, %65
  %69 = load i32, i32* %28, align 4
  %70 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 0, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %71 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 1, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %72 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 2, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %73 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 0, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %74 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 1, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %75 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 2, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %76 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 0, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %77 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 1, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %78 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 2, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %79 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 0, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %80 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 1, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %81 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %69, i32 2, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %82 = load i32, i32* %28, align 4
  %83 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %82, i8 0)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %84 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %82, i8 1)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %85 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %82, i8 2)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %86 = load i32, i32* %28, align 4
  %87 = call float @dx.op.rayQuery_StateScalar.f32(i32 198, i32 %86)  ; RayQuery_RayTMin(rayQueryHandle)
  %88 = fmul fast float %70, %83
  %89 = call float @dx.op.tertiary.f32(i32 46, float %73, float %84, float %88)  ; FMad(a,b,c)
  %90 = call float @dx.op.tertiary.f32(i32 46, float %76, float %85, float %89)  ; FMad(a,b,c)
  %91 = call float @dx.op.tertiary.f32(i32 46, float %79, float %87, float %90)  ; FMad(a,b,c)
  %92 = fmul fast float %71, %83
  %93 = call float @dx.op.tertiary.f32(i32 46, float %74, float %84, float %92)  ; FMad(a,b,c)
  %94 = call float @dx.op.tertiary.f32(i32 46, float %77, float %85, float %93)  ; FMad(a,b,c)
  %95 = call float @dx.op.tertiary.f32(i32 46, float %80, float %87, float %94)  ; FMad(a,b,c)
  %96 = fmul fast float %72, %83
  %97 = call float @dx.op.tertiary.f32(i32 46, float %75, float %84, float %96)  ; FMad(a,b,c)
  %98 = call float @dx.op.tertiary.f32(i32 46, float %78, float %85, float %97)  ; FMad(a,b,c)
  %99 = call float @dx.op.tertiary.f32(i32 46, float %81, float %87, float %98)  ; FMad(a,b,c)
  %100 = fadd fast float %66, %91
  %101 = fadd fast float %67, %95
  %102 = fadd fast float %68, %99
  %103 = load i32, i32* %28, align 4
  %104 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 207, i32 %103)  ; RayQuery_CommittedInstanceIndex(rayQueryHandle)
  %105 = load i32, i32* %28, align 4
  %106 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 208, i32 %105)  ; RayQuery_CommittedInstanceID(rayQueryHandle)
  %107 = mul i32 %106, 2
  %108 = add i32 %104, %107
  %109 = uitofp i32 %108 to float
  %110 = fadd fast float %36, %109
  %111 = load i32, i32* %28, align 4
  %112 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 210, i32 %111)  ; RayQuery_CommittedPrimitiveIndex(rayQueryHandle)
  %113 = load i32, i32* %28, align 4
  %114 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 209, i32 %113)  ; RayQuery_CommittedGeometryIndex(rayQueryHandle)
  %115 = mul i32 %114, 2
  %116 = add i32 %112, %115
  %117 = uitofp i32 %116 to float
  %118 = fadd fast float %110, %117
  %119 = load i32, i32* %28, align 4
  %120 = call i1 @dx.op.rayQuery_StateScalar.i1(i32 192, i32 %119)  ; RayQuery_CommittedTriangleFrontFace(rayQueryHandle)
  br i1 %120, label %143, label %138

; <label>:121                                     ; preds = %14
  %122 = add i32 %11, %15
  %123 = add i32 %12, %15
  %124 = add i32 %13, %15
  %125 = uitofp i32 %122 to float
  %126 = uitofp i32 %123 to float
  %127 = uitofp i32 %124 to float
  %128 = call float @dx.op.dot3.f32(i32 55, float %125, float %126, float %127, float %125, float %126, float %127)  ; Dot3(ax,ay,az,bx,by,bz)
  %129 = call float @dx.op.unary.f32(i32 25, float %128)  ; Rsqrt(value)
  %130 = fmul fast float %125, %129
  %131 = fmul fast float %126, %129
  %132 = fmul fast float %127, %129
  %133 = getelementptr [3 x i32], [3 x i32]* %2, i32 0, i32 %15
  %134 = load i32, i32* %133, align 4
  call void @dx.op.rayQuery_TraceRayInline(i32 179, i32 %134, %dx.types.Handle %9, i32 1, i32 255, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %130, float %131, float %132, float 1.000000e+01)  ; RayQuery_TraceRayInline(rayQueryHandle,accelerationStructure,rayFlags,instanceInclusionMask,origin_X,origin_Y,origin_Z,tMin,direction_X,direction_Y,direction_Z,tMax)
  %135 = load i32, i32* %133, align 4
  %136 = call i1 @dx.op.rayQuery_Proceed.i1(i32 180, i32 %135)  ; RayQuery_Proceed(rayQueryHandle)
  %137 = add i32 %15, 1
  br label %14

; <label>:138                                     ; preds = %17
  %139 = fsub fast float -0.000000e+00, %100
  %140 = fsub fast float -0.000000e+00, %101
  %141 = fsub fast float -0.000000e+00, %102
  %142 = fsub fast float -0.000000e+00, %118
  br label %143

; <label>:143                                     ; preds = %138, %17
  %144 = phi float [ %100, %17 ], [ %139, %138 ]
  %145 = phi float [ %101, %17 ], [ %140, %138 ]
  %146 = phi float [ %102, %17 ], [ %141, %138 ]
  %147 = phi float [ %118, %17 ], [ %142, %138 ]
  %148 = call float @dx.op.rayQuery_StateScalar.f32(i32 200, i32 %1)  ; RayQuery_CommittedRayT(rayQueryHandle)
  %149 = call float @dx.op.rayQuery_StateVector.f32(i32 194, i32 %1, i8 0)  ; RayQuery_CommittedTriangleBarycentrics(rayQueryHandle,component)
  %150 = call float @dx.op.rayQuery_StateVector.f32(i32 194, i32 %1, i8 1)  ; RayQuery_CommittedTriangleBarycentrics(rayQueryHandle,component)
  %151 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 195, i32 %1)  ; RayQuery_RayFlags(rayQueryHandle)
  %152 = uitofp i32 %151 to float
  %153 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %1, i8 0)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %154 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %1, i8 1)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %155 = call float @dx.op.rayQuery_StateVector.f32(i32 211, i32 %1, i8 2)  ; RayQuery_CommittedObjectRayOrigin(rayQueryHandle,component)
  %156 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %157 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %158 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 0)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %159 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %160 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %161 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 1)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %162 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %163 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %164 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 2)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %165 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 0, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %166 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 1, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %167 = call float @dx.op.rayQuery_StateMatrix.f32(i32 188, i32 %1, i32 2, i8 3)  ; RayQuery_CommittedObjectToWorld3x4(rayQueryHandle,row,col)
  %168 = fmul fast float %153, %156
  %169 = call float @dx.op.tertiary.f32(i32 46, float %154, float %159, float %168)  ; FMad(a,b,c)
  %170 = call float @dx.op.tertiary.f32(i32 46, float %155, float %162, float %169)  ; FMad(a,b,c)
  %171 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %165, float %170)  ; FMad(a,b,c)
  %172 = fmul fast float %153, %157
  %173 = call float @dx.op.tertiary.f32(i32 46, float %154, float %160, float %172)  ; FMad(a,b,c)
  %174 = call float @dx.op.tertiary.f32(i32 46, float %155, float %163, float %173)  ; FMad(a,b,c)
  %175 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %166, float %174)  ; FMad(a,b,c)
  %176 = fmul fast float %153, %158
  %177 = call float @dx.op.tertiary.f32(i32 46, float %154, float %161, float %176)  ; FMad(a,b,c)
  %178 = call float @dx.op.tertiary.f32(i32 46, float %155, float %164, float %177)  ; FMad(a,b,c)
  %179 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float %167, float %178)  ; FMad(a,b,c)
  %180 = fadd fast float %148, %171
  %181 = fadd fast float %149, %175
  %182 = fadd fast float %150, %179
  %183 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %184 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %185 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 0)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %186 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %187 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %188 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 1)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %189 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %190 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %191 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 2)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %192 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 0, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %193 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 1, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %194 = call float @dx.op.rayQuery_StateMatrix.f32(i32 189, i32 %1, i32 2, i8 3)  ; RayQuery_CommittedWorldToObject3x4(rayQueryHandle,row,col)
  %195 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %1, i8 0)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %196 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %1, i8 1)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %197 = call float @dx.op.rayQuery_StateVector.f32(i32 197, i32 %1, i8 2)  ; RayQuery_WorldRayDirection(rayQueryHandle,component)
  %198 = call float @dx.op.rayQuery_StateScalar.f32(i32 198, i32 %1)  ; RayQuery_RayTMin(rayQueryHandle)
  %199 = fmul fast float %183, %195
  %200 = call float @dx.op.tertiary.f32(i32 46, float %186, float %196, float %199)  ; FMad(a,b,c)
  %201 = call float @dx.op.tertiary.f32(i32 46, float %189, float %197, float %200)  ; FMad(a,b,c)
  %202 = call float @dx.op.tertiary.f32(i32 46, float %192, float %198, float %201)  ; FMad(a,b,c)
  %203 = fmul fast float %184, %195
  %204 = call float @dx.op.tertiary.f32(i32 46, float %187, float %196, float %203)  ; FMad(a,b,c)
  %205 = call float @dx.op.tertiary.f32(i32 46, float %190, float %197, float %204)  ; FMad(a,b,c)
  %206 = call float @dx.op.tertiary.f32(i32 46, float %193, float %198, float %205)  ; FMad(a,b,c)
  %207 = fmul fast float %185, %195
  %208 = call float @dx.op.tertiary.f32(i32 46, float %188, float %196, float %207)  ; FMad(a,b,c)
  %209 = call float @dx.op.tertiary.f32(i32 46, float %191, float %197, float %208)  ; FMad(a,b,c)
  %210 = call float @dx.op.tertiary.f32(i32 46, float %194, float %198, float %209)  ; FMad(a,b,c)
  %211 = fadd fast float %180, %202
  %212 = fadd fast float %181, %206
  %213 = fadd fast float %182, %210
  %214 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 207, i32 %1)  ; RayQuery_CommittedInstanceIndex(rayQueryHandle)
  %215 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 208, i32 %1)  ; RayQuery_CommittedInstanceID(rayQueryHandle)
  %216 = mul i32 %215, 2
  %217 = add i32 %214, %216
  %218 = uitofp i32 %217 to float
  %219 = fadd fast float %152, %218
  %220 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 210, i32 %1)  ; RayQuery_CommittedPrimitiveIndex(rayQueryHandle)
  %221 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 209, i32 %1)  ; RayQuery_CommittedGeometryIndex(rayQueryHandle)
  %222 = mul i32 %221, 2
  %223 = add i32 %220, %222
  %224 = uitofp i32 %223 to float
  %225 = fadd fast float %219, %224
  %226 = call i1 @dx.op.rayQuery_StateScalar.i1(i32 192, i32 %1)  ; RayQuery_CommittedTriangleFrontFace(rayQueryHandle)
  br i1 %226, label %232, label %227

; <label>:227                                     ; preds = %143
  %228 = fsub fast float -0.000000e+00, %211
  %229 = fsub fast float -0.000000e+00, %212
  %230 = fsub fast float -0.000000e+00, %213
  %231 = fsub fast float -0.000000e+00, %225
  br label %232

; <label>:232                                     ; preds = %227, %143
  %233 = phi float [ %211, %143 ], [ %228, %227 ]
  %234 = phi float [ %212, %143 ], [ %229, %227 ]
  %235 = phi float [ %213, %143 ], [ %230, %227 ]
  %236 = phi float [ %225, %143 ], [ %231, %227 ]
  %237 = fadd fast float %144, %233
  %238 = fadd fast float %145, %234
  %239 = fadd fast float %146, %235
  %240 = fadd fast float %147, %236
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %10, i32 %11, i32 0, float %237, float %238, float %239, float %240, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { nounwind readonly }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 5}
!4 = !{!5, !8, null, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* undef, !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* undef, !"results", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 16}
!11 = !{void ()* @several, !"several", null, !4, !12}
!12 = !{i32 0, i64 33554448, i32 4, !13}
!13 = !{i32 1, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%far = type { [1 x i32] }
%struct.RaytracingAccelerationStructure = type { i32 }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.f32 = type { float, float, float, float }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
declare i32 @dx.op.allocateRayQuery(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #2

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #2

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #0

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind
declare void @dx.op.rayQuery_TraceRayInline(i32, i32, %dx.types.Handle, i32, i32, float, float, float, float, float, float, float, float) #1

; Function Attrs: nounwind
declare i1 @dx.op.rayQuery_Proceed.i1(i32, i32) #1

; Function Attrs: nounwind readonly
declare i32 @dx.op.rayQuery_StateScalar.i32(i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @shade() {
  %1 = call i32 @dx.op.allocateRayQuery(i32 178, i32 516)  ; AllocateRayQuery(constRayFlags)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %2, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %8 = extractvalue %dx.types.CBufRet.f32 %7, 0
  %9 = call float @dx.op.dot3.f32(i32 55, float %4, float %5, float %6, float %4, float %5, float %6)  ; Dot3(ax,ay,az,bx,by,bz)
  %10 = call float @dx.op.unary.f32(i32 25, float %9)  ; Rsqrt(value)
  %11 = fmul fast float %4, %10
  %12 = fmul fast float %5, %10
  %13 = fmul fast float %6, %10
  call void @dx.op.rayQuery_TraceRayInline(i32 179, i32 %1, %dx.types.Handle %3, i32 516, i32 15, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %11, float %12, float %13, float %8)  ; RayQuery_TraceRayInline(rayQueryHandle,accelerationStructure,rayFlags,instanceInclusionMask,origin_X,origin_Y,origin_Z,tMin,direction_X,direction_Y,direction_Z,tMax)
  br label %14

; <label>:14                                      ; preds = %20, %0
  %15 = phi i32 [ 0, %0 ], [ %21, %20 ]
  %16 = call i1 @dx.op.rayQuery_Proceed.i1(i32 180, i32 %1)  ; RayQuery_Proceed(rayQueryHandle)
  br i1 %16, label %20, label %17

; <label>:17                                      ; preds = %14
  %18 = call i32 @dx.op.rayQuery_StateScalar.i32(i32 184, i32 %1)  ; RayQuery_CommittedStatus(rayQueryHandle)
  %19 = icmp ne i32 %18, 0
  br i1 %19, label %22, label %24

; <label>:20                                      ; preds = %14
  %21 = add i32 %15, 1
  br label %14

; <label>:22                                      ; preds = %17
  %23 = icmp ult i32 %15, 10
  br label %24

; <label>:24                                      ; preds = %22, %17
  %25 = phi i1 [ false, %17 ], [ %23, %22 ]
  %26 = select i1 %25, float 0x3FC99999A0000000, float 1.000000e+00
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %26)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %26)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %26)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %26)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { nounwind readonly }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!10}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 5}
!4 = !{!5, null, !8, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* undef, !"far.geometry", i32 0, i32 1, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %far* undef, !"far", i32 0, i32 0, i32 1, i32 4, null}
!10 = !{[5 x i32] [i32 3, i32 4, i32 0, i32 0, i32 0]}
!11 = !{void ()* @shade, !"shade", !12, !4, !20}
!12 = !{!13, !17, null}
!13 = !{!14}
!14 = !{i32 0, !"PLACE", i8 9, i8 0, !15, i8 2, i32 1, i8 3, i32 0, i8 0, !16}
!15 = !{i32 0}
!16 = !{i32 3, i32 7}
!17 = !{!18}
!18 = !{i32 0, !"SV_Target", i8 9, i8 16, !15, i8 0, i32 1, i8 4, i32 0, i8 0, !19}
!19 = !{i32 3, i32 15}
!20 = !{i32 0, i64 33554432}
